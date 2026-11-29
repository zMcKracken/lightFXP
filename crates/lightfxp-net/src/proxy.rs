// SPDX-License-Identifier: GPL-3.0-or-later

//! Proxies that carry any connection: SOCKS 4, SOCKS 4a, SOCKS 5 and HTTP
//! `CONNECT`.
//!
//! Each is spoken over a stream already connected to the proxy. Once the
//! proxy agrees, the same stream is the connection to the target and
//! everything else (FTP, TLS) runs over it unchanged.
//!
//! SOCKS can also listen on our behalf (`BIND`), which is what active-mode
//! FTP needs: the proxy says where it listens, the server is told that
//! address, and a second reply announces that the server has connected.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// How a proxy is spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TunnelKind {
    /// SOCKS 4: IPv4 addresses only, resolved here.
    Socks4,
    /// SOCKS 4a: the proxy resolves host names.
    Socks4a,
    /// SOCKS 5 (RFC 1928), with user name and password (RFC 1929) when given.
    Socks5,
    /// HTTP `CONNECT`, with Basic authentication when a user name is given.
    Http,
}

/// A proxy and how to log in to it.
#[derive(Clone, PartialEq, Eq)]
pub struct Tunnel {
    /// The protocol.
    pub kind: TunnelKind,
    /// Where the proxy is.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The user name. Empty for none.
    pub user: String,
    /// The password.
    pub password: String,
}

// The password must not end up in a log or an error message.
impl std::fmt::Debug for Tunnel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tunnel")
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// Why a proxy did not give us the connection.
#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    /// The connection to the proxy failed.
    #[error("the connection to the proxy failed: {0}")]
    Io(#[from] std::io::Error),
    /// The proxy said no.
    #[error("the proxy refused: {0}")]
    Refused(String),
    /// The proxy wants credentials, or did not accept the ones given.
    #[error("the proxy did not accept the user name and password")]
    Authentication,
    /// The request cannot be made through this kind of proxy.
    #[error("{0}")]
    Unsupported(&'static str),
    /// What came back is not what the protocol says.
    #[error("the proxy answered with something that is not {0}")]
    Protocol(&'static str),
}

fn text_field(text: &str, what: &'static str) -> Result<Vec<u8>, ProxyError> {
    // A NUL would end the field early; a length over 255 cannot be written.
    if text.len() > 255 || text.bytes().any(|byte| byte == 0) {
        return Err(ProxyError::Unsupported(what));
    }
    Ok(text.as_bytes().to_vec())
}

async fn resolve_v4(host: &str, port: u16) -> Result<Ipv4Addr, ProxyError> {
    if let Ok(address) = host.parse::<Ipv4Addr>() {
        return Ok(address);
    }
    tokio::net::lookup_host((host, port))
        .await?
        .find_map(|address| match address.ip() {
            IpAddr::V4(v4) => Some(v4),
            IpAddr::V6(_) => None,
        })
        .ok_or(ProxyError::Unsupported(
            "SOCKS 4 carries IPv4 addresses only, and the host has none",
        ))
}

const CONNECT: u8 = 1;
const BIND: u8 = 2;

// ---- SOCKS 4 and 4a ------------------------------------------------------

async fn socks4_request<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
    command: u8,
    host: &str,
    port: u16,
) -> Result<SocketAddr, ProxyError> {
    let user = text_field(
        &tunnel.user,
        "the proxy user name is not usable with SOCKS 4",
    )?;
    let mut request = vec![4, command];
    request.extend_from_slice(&port.to_be_bytes());
    let by_name = tunnel.kind == TunnelKind::Socks4a && host.parse::<Ipv4Addr>().is_err();
    if by_name {
        // 0.0.0.x with x not zero: "the name follows".
        request.extend_from_slice(&[0, 0, 0, 1]);
    } else {
        request.extend_from_slice(&resolve_v4(host, port).await?.octets());
    }
    request.extend_from_slice(&user);
    request.push(0);
    if by_name {
        request.extend_from_slice(&text_field(
            host,
            "the host name is not usable with SOCKS 4a",
        )?);
        request.push(0);
    }
    stream.write_all(&request).await?;
    stream.flush().await?;
    socks4_reply(stream).await
}

async fn socks4_reply<S: AsyncRead + Unpin>(stream: &mut S) -> Result<SocketAddr, ProxyError> {
    let mut reply = [0u8; 8];
    stream.read_exact(&mut reply).await?;
    let [version, code, port_high, port_low, a, b, c, d] = reply;
    if version != 0 {
        return Err(ProxyError::Protocol("SOCKS 4"));
    }
    match code {
        90 => Ok(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(a, b, c, d)),
            u16::from_be_bytes([port_high, port_low]),
        )),
        91 => Err(ProxyError::Refused("request rejected or failed".to_owned())),
        92 => Err(ProxyError::Refused(
            "the proxy could not reach the ident service on this computer".to_owned(),
        )),
        93 => Err(ProxyError::Refused(
            "the ident service on this computer reported another user".to_owned(),
        )),
        other => Err(ProxyError::Refused(format!("code {other}"))),
    }
}

// ---- SOCKS 5 -------------------------------------------------------------

async fn socks5_greet<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
) -> Result<(), ProxyError> {
    const NO_AUTHENTICATION: u8 = 0;
    const USER_AND_PASSWORD: u8 = 2;
    let with_credentials = !tunnel.user.is_empty();
    let greeting: &[u8] = if with_credentials {
        &[5, 2, NO_AUTHENTICATION, USER_AND_PASSWORD]
    } else {
        &[5, 1, NO_AUTHENTICATION]
    };
    stream.write_all(greeting).await?;
    stream.flush().await?;
    let mut choice = [0u8; 2];
    stream.read_exact(&mut choice).await?;
    match choice {
        [5, NO_AUTHENTICATION] => Ok(()),
        [5, USER_AND_PASSWORD] if with_credentials => {
            let user = text_field(&tunnel.user, "the proxy user name is too long for SOCKS 5")?;
            let password = text_field(
                &tunnel.password,
                "the proxy password is too long for SOCKS 5",
            )?;
            let mut login = vec![1, u8::try_from(user.len()).unwrap_or(u8::MAX)];
            login.extend_from_slice(&user);
            login.push(u8::try_from(password.len()).unwrap_or(u8::MAX));
            login.extend_from_slice(&password);
            stream.write_all(&login).await?;
            stream.flush().await?;
            let mut verdict = [0u8; 2];
            stream.read_exact(&mut verdict).await?;
            if verdict == [1, 0] {
                Ok(())
            } else {
                Err(ProxyError::Authentication)
            }
        }
        [5, _] => Err(ProxyError::Authentication),
        _ => Err(ProxyError::Protocol("SOCKS 5")),
    }
}

async fn socks5_request<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    command: u8,
    host: &str,
    port: u16,
) -> Result<SocketAddr, ProxyError> {
    let mut request = vec![5, command, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            request.push(1);
            request.extend_from_slice(&v4.octets());
        }
        Ok(IpAddr::V6(v6)) => {
            request.push(4);
            request.extend_from_slice(&v6.octets());
        }
        Err(_) => {
            let name = text_field(host, "the host name is too long for SOCKS 5")?;
            request.push(3);
            request.push(u8::try_from(name.len()).unwrap_or(u8::MAX));
            request.extend_from_slice(&name);
        }
    }
    request.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&request).await?;
    stream.flush().await?;
    socks5_reply(stream).await
}

async fn socks5_reply<S: AsyncRead + Unpin>(stream: &mut S) -> Result<SocketAddr, ProxyError> {
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).await?;
    let [version, code, _, address_type] = head;
    if version != 5 {
        return Err(ProxyError::Protocol("SOCKS 5"));
    }
    let address = match address_type {
        1 => {
            let mut octets = [0u8; 4];
            stream.read_exact(&mut octets).await?;
            IpAddr::V4(Ipv4Addr::from(octets))
        }
        4 => {
            let mut octets = [0u8; 16];
            stream.read_exact(&mut octets).await?;
            IpAddr::V6(Ipv6Addr::from(octets))
        }
        3 => {
            // A name where an address was asked for: read past it.
            let length = usize::from(stream.read_u8().await?);
            let mut name = vec![0u8; length];
            stream.read_exact(&mut name).await?;
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        }
        _ => return Err(ProxyError::Protocol("SOCKS 5")),
    };
    let port = stream.read_u16().await?;
    let reason = match code {
        0 => return Ok(SocketAddr::new(address, port)),
        1 => "general failure",
        2 => "the proxy's rules do not allow this connection",
        3 => "network unreachable",
        4 => "host unreachable",
        5 => "connection refused",
        6 => "the connection timed out",
        7 => "the proxy does not support this kind of request",
        8 => "the proxy does not support this kind of address",
        _ => "unknown error",
    };
    Err(ProxyError::Refused(reason.to_owned()))
}

// ---- HTTP CONNECT ---------------------------------------------------------

fn base64(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let bytes = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let group = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
        for (index, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                let sextet = usize::try_from((group >> shift) & 0x3f).unwrap_or(0);
                output.push(char::from(ALPHABET.get(sextet).copied().unwrap_or(b'=')));
            } else {
                output.push('=');
            }
        }
    }
    output
}

async fn http_connect<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
    host: &str,
    port: u16,
) -> Result<(), ProxyError> {
    // A line break in any of these would let them add headers of their own.
    let clean = |text: &str| {
        !text
            .bytes()
            .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0)
    };
    if !clean(host) || !clean(&tunnel.user) || !clean(&tunnel.password) {
        return Err(ProxyError::Unsupported(
            "the host name or the proxy credentials contain a line break",
        ));
    }
    let authority = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut request = format!("CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n");
    if !tunnel.user.is_empty() {
        let credentials = format!("{}:{}", tunnel.user, tunnel.password);
        request.push_str("Proxy-Authorization: Basic ");
        request.push_str(&base64(credentials.as_bytes()));
        request.push_str("\r\n");
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await?;
    stream.flush().await?;

    // Read the answer's head and not one byte more: what follows the blank
    // line already belongs to the tunnelled connection.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Err(ProxyError::Protocol("an HTTP answer"));
        }
        head.push(stream.read_u8().await?);
    }
    let text = String::from_utf8_lossy(&head);
    let status_line = text.lines().next().unwrap_or("");
    let mut parts = status_line.splitn(3, ' ');
    let (Some(version), Some(status)) = (parts.next(), parts.next()) else {
        return Err(ProxyError::Protocol("an HTTP answer"));
    };
    if !version.starts_with("HTTP/") {
        return Err(ProxyError::Protocol("an HTTP answer"));
    }
    match status.parse::<u16>() {
        Ok(200..=299) => Ok(()),
        // 407 is what the standard says; tinyproxy answers 401.
        Ok(401 | 407) => Err(ProxyError::Authentication),
        Ok(_) => Err(ProxyError::Refused(
            status_line.trim_start_matches(version).trim().to_owned(),
        )),
        Err(_) => Err(ProxyError::Protocol("an HTTP answer")),
    }
}

// ---- The three things a caller asks for --------------------------------------

/// A proxy that hangs up instead of answering has refused: OpenSSH's
/// dynamic forwarding does that when it cannot reach the target.
fn hung_up<T>(result: Result<T, ProxyError>) -> Result<T, ProxyError> {
    match result {
        Err(ProxyError::Io(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => Err(
            ProxyError::Refused("the proxy closed the connection without answering".to_owned()),
        ),
        other => other,
    }
}

/// Asks the proxy at the other end of `stream` for a connection to
/// `host:port`. On success the stream is that connection.
pub async fn open<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
    host: &str,
    port: u16,
) -> Result<(), ProxyError> {
    let asked = async {
        match tunnel.kind {
            TunnelKind::Socks4 | TunnelKind::Socks4a => {
                socks4_request(stream, tunnel, CONNECT, host, port)
                    .await
                    .map(drop)
            }
            TunnelKind::Socks5 => {
                socks5_greet(stream, tunnel).await?;
                socks5_request(stream, CONNECT, host, port).await.map(drop)
            }
            TunnelKind::Http => http_connect(stream, tunnel, host, port).await,
        }
    };
    hung_up(asked.await)
}

/// Asks a SOCKS proxy to listen for a connection from `host:port`, the
/// server that an active-mode transfer will have connect to us. Returns the
/// address the proxy listens on, to be announced with `PORT` or `EPRT`.
pub async fn listen<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
    host: &str,
    port: u16,
) -> Result<SocketAddr, ProxyError> {
    match tunnel.kind {
        TunnelKind::Socks4 | TunnelKind::Socks4a => {
            socks4_request(stream, tunnel, BIND, host, port).await
        }
        TunnelKind::Socks5 => {
            socks5_greet(stream, tunnel).await?;
            socks5_request(stream, BIND, host, port).await
        }
        TunnelKind::Http => Err(ProxyError::Unsupported(
            "active mode is not possible through an HTTP proxy: use passive mode",
        )),
    }
}

/// After [`listen`]: waits for the proxy to say that the server connected.
/// Returns the address it connected from; the stream is then the data
/// connection.
pub async fn accepted<S: AsyncRead + Unpin>(
    stream: &mut S,
    tunnel: &Tunnel,
) -> Result<SocketAddr, ProxyError> {
    match tunnel.kind {
        TunnelKind::Socks4 | TunnelKind::Socks4a => socks4_reply(stream).await,
        TunnelKind::Socks5 => socks5_reply(stream).await,
        TunnelKind::Http => Err(ProxyError::Unsupported(
            "active mode is not possible through an HTTP proxy: use passive mode",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::duplex;

    fn tunnel(kind: TunnelKind, user: &str, password: &str) -> Tunnel {
        Tunnel {
            kind,
            host: "proxy.example.org".to_owned(),
            port: 1080,
            user: user.to_owned(),
            password: password.to_owned(),
        }
    }

    /// Plays the proxy: for each step, expects exactly these bytes and
    /// answers with those.
    async fn proxy_side(mut stream: tokio::io::DuplexStream, script: Vec<(Vec<u8>, Vec<u8>)>) {
        for (expected, answer) in script {
            let mut received = vec![0u8; expected.len()];
            stream.read_exact(&mut received).await.unwrap();
            assert_eq!(received, expected, "what the client sent");
            stream.write_all(&answer).await.unwrap();
        }
    }

    async fn run<T>(
        script: Vec<(Vec<u8>, Vec<u8>)>,
        client: impl AsyncFnOnce(tokio::io::DuplexStream) -> T,
    ) -> T {
        let (ours, theirs) = duplex(4096);
        let proxy = tokio::spawn(proxy_side(theirs, script));
        let result = client(ours).await;
        proxy.await.unwrap();
        result
    }

    #[tokio::test]
    async fn socks4_connect_as_the_protocol_lays_it_out() {
        // VN 4, CD 1, port 2121 (0x0849), 192.0.2.7, user "me", NUL.
        let request = vec![4, 1, 0x08, 0x49, 192, 0, 2, 7, b'm', b'e', 0];
        let granted = vec![0, 90, 0, 0, 0, 0, 0, 0];
        let script = vec![(request, granted)];
        let tunnel = tunnel(TunnelKind::Socks4, "me", "ignored");
        run(script, async |mut stream| {
            open(&mut stream, &tunnel, "192.0.2.7", 2121).await
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn socks4a_sends_the_name_for_the_proxy_to_resolve() {
        let mut request = vec![4, 1, 0x00, 0x15, 0, 0, 0, 1, 0];
        request.extend_from_slice(b"ftp.example.org\0");
        let script = vec![(request, vec![0, 90, 0, 0, 0, 0, 0, 0])];
        let tunnel = tunnel(TunnelKind::Socks4a, "", "");
        run(script, async |mut stream| {
            open(&mut stream, &tunnel, "ftp.example.org", 21).await
        })
        .await
        .unwrap();

        // An address is sent as an address, even to a 4a proxy.
        let request = vec![4, 1, 0x00, 0x15, 10, 1, 2, 3, 0];
        let script = vec![(request, vec![0, 90, 0, 0, 0, 0, 0, 0])];
        run(script, async |mut stream| {
            open(&mut stream, &tunnel, "10.1.2.3", 21).await
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn socks4_refusals_say_why() {
        for (code, expected) in [
            (91, "rejected"),
            (92, "ident"),
            (93, "another user"),
            (77, "code 77"),
        ] {
            let request = vec![4, 1, 0, 21, 192, 0, 2, 7, 0];
            let script = vec![(request, vec![0, code, 0, 0, 0, 0, 0, 0])];
            let tunnel = tunnel(TunnelKind::Socks4, "", "");
            let error = run(script, async |mut stream| {
                open(&mut stream, &tunnel, "192.0.2.7", 21).await
            })
            .await
            .unwrap_err();
            assert!(error.to_string().contains(expected), "{code}: {error}");
        }
        // An answer that does not start as the protocol says.
        let script = vec![(
            vec![4, 1, 0, 21, 192, 0, 2, 7, 0],
            vec![4, 90, 0, 0, 0, 0, 0, 0],
        )];
        let tunnel = tunnel(TunnelKind::Socks4, "", "");
        let error = run(script, async |mut stream| {
            open(&mut stream, &tunnel, "192.0.2.7", 21).await
        })
        .await
        .unwrap_err();
        assert!(matches!(error, ProxyError::Protocol(_)));
    }

    #[tokio::test]
    async fn socks5_without_and_with_a_password() {
        // No credentials: only "no authentication" is offered.
        let mut request = vec![5, 1, 0, 3, 15];
        request.extend_from_slice(b"ftp.example.org");
        request.extend_from_slice(&[0, 21]);
        let script = vec![
            (vec![5, 1, 0], vec![5, 0]),
            (request.clone(), vec![5, 0, 0, 1, 10, 0, 0, 1, 0x04, 0x38]),
        ];
        let plain = tunnel(TunnelKind::Socks5, "", "");
        run(script, async |mut stream| {
            open(&mut stream, &plain, "ftp.example.org", 21).await
        })
        .await
        .unwrap();

        // Credentials: both methods are offered, the proxy picks the password.
        let script = vec![
            (vec![5, 2, 0, 2], vec![5, 2]),
            (vec![1, 2, b'm', b'e', 3, b'p', b'w', b'd'], vec![1, 0]),
            (request.clone(), vec![5, 0, 0, 1, 10, 0, 0, 1, 0x04, 0x38]),
        ];
        let with_password = tunnel(TunnelKind::Socks5, "me", "pwd");
        run(script, async |mut stream| {
            open(&mut stream, &with_password, "ftp.example.org", 21).await
        })
        .await
        .unwrap();

        // Credentials offered, and the proxy does not ask for them.
        let script = vec![
            (vec![5, 2, 0, 2], vec![5, 0]),
            (request, vec![5, 0, 0, 1, 10, 0, 0, 1, 0x04, 0x38]),
        ];
        run(script, async |mut stream| {
            open(&mut stream, &with_password, "ftp.example.org", 21).await
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn socks5_addresses_of_both_families() {
        let v4 = vec![5, 1, 0, 1, 192, 0, 2, 7, 0x08, 0x49];
        let script = vec![
            (vec![5, 1, 0], vec![5, 0]),
            (v4, vec![5, 0, 0, 1, 0, 0, 0, 0, 0, 0]),
        ];
        let tunnel = tunnel(TunnelKind::Socks5, "", "");
        run(script, async |mut stream| {
            open(&mut stream, &tunnel, "192.0.2.7", 2121).await
        })
        .await
        .unwrap();

        let mut v6 = vec![5, 1, 0, 4];
        v6.extend_from_slice(&"2001:db8::7".parse::<Ipv6Addr>().unwrap().octets());
        v6.extend_from_slice(&[0, 21]);
        // The proxy answers with an IPv6 bound address: 16 bytes to read past.
        let mut granted = vec![5, 0, 0, 4];
        granted.extend_from_slice(&[0; 16]);
        granted.extend_from_slice(&[0, 0]);
        let script = vec![(vec![5, 1, 0], vec![5, 0]), (v6, granted)];
        run(script, async |mut stream| {
            open(&mut stream, &tunnel, "2001:db8::7", 21).await
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn socks5_refusals() {
        let wrong_password = vec![
            (vec![5, 2, 0, 2], vec![5, 2]),
            (vec![1, 2, b'm', b'e', 1, b'x'], vec![1, 1]),
        ];
        let tunnel_with = tunnel(TunnelKind::Socks5, "me", "x");
        let error = run(wrong_password, async |mut stream| {
            open(&mut stream, &tunnel_with, "192.0.2.7", 21).await
        })
        .await
        .unwrap_err();
        assert!(matches!(error, ProxyError::Authentication));

        // The proxy wants a method we did not offer.
        let none_acceptable = vec![(vec![5, 1, 0], vec![5, 0xff])];
        let plain = tunnel(TunnelKind::Socks5, "", "");
        let error = run(none_acceptable, async |mut stream| {
            open(&mut stream, &plain, "192.0.2.7", 21).await
        })
        .await
        .unwrap_err();
        assert!(matches!(error, ProxyError::Authentication));

        for (code, expected) in [
            (1, "general failure"),
            (2, "rules"),
            (3, "network unreachable"),
            (4, "host unreachable"),
            (5, "connection refused"),
            (6, "timed out"),
            (7, "kind of request"),
            (8, "kind of address"),
            (99, "unknown"),
        ] {
            let script = vec![
                (vec![5, 1, 0], vec![5, 0]),
                (
                    vec![5, 1, 0, 1, 192, 0, 2, 7, 0, 21],
                    vec![5, code, 0, 1, 0, 0, 0, 0, 0, 0],
                ),
            ];
            let error = run(script, async |mut stream| {
                open(&mut stream, &plain, "192.0.2.7", 21).await
            })
            .await
            .unwrap_err();
            assert!(error.to_string().contains(expected), "{code}: {error}");
        }
    }

    #[tokio::test]
    async fn socks5_listens_for_the_server_and_says_when_it_arrived() {
        let tunnel = tunnel(TunnelKind::Socks5, "", "");
        let script = vec![
            (vec![5, 1, 0], vec![5, 0]),
            // BIND for the server at 192.0.2.7:21; the proxy listens on 198.51.100.9:40000.
            (
                vec![5, 2, 0, 1, 192, 0, 2, 7, 0, 21],
                vec![5, 0, 0, 1, 198, 51, 100, 9, 0x9c, 0x40],
            ),
            // Later: the server connected from 192.0.2.7:20.
            (Vec::new(), vec![5, 0, 0, 1, 192, 0, 2, 7, 0, 20]),
        ];
        let (announce, from) = run(script, async |mut stream| {
            let announce = listen(&mut stream, &tunnel, "192.0.2.7", 21).await.unwrap();
            let from = accepted(&mut stream, &tunnel).await.unwrap();
            (announce, from)
        })
        .await;
        assert_eq!(announce, "198.51.100.9:40000".parse().unwrap());
        assert_eq!(from, "192.0.2.7:20".parse().unwrap());
    }

    #[tokio::test]
    async fn socks4_listens_too() {
        let tunnel = tunnel(TunnelKind::Socks4, "", "");
        let script = vec![
            (
                vec![4, 2, 0, 21, 192, 0, 2, 7, 0],
                vec![0, 90, 0x9c, 0x40, 198, 51, 100, 9],
            ),
            (Vec::new(), vec![0, 90, 0, 20, 192, 0, 2, 7]),
        ];
        let (announce, from) = run(script, async |mut stream| {
            let announce = listen(&mut stream, &tunnel, "192.0.2.7", 21).await.unwrap();
            (announce, accepted(&mut stream, &tunnel).await.unwrap())
        })
        .await;
        assert_eq!(announce, "198.51.100.9:40000".parse().unwrap());
        assert_eq!(from, "192.0.2.7:20".parse().unwrap());
    }

    #[tokio::test]
    async fn http_connect_with_and_without_credentials() {
        let request = b"CONNECT ftp.example.org:21 HTTP/1.1\r\nHost: ftp.example.org:21\r\n\r\n";
        let script = vec![(
            request.to_vec(),
            b"HTTP/1.1 200 Connection established\r\nVia: test\r\n\r\n220 hello\r\n".to_vec(),
        )];
        let plain = tunnel(TunnelKind::Http, "", "");
        let after = run(script, async |mut stream| {
            open(&mut stream, &plain, "ftp.example.org", 21)
                .await
                .unwrap();
            // What follows the blank line is the server's greeting, untouched.
            let mut greeting = [0u8; 11];
            stream.read_exact(&mut greeting).await.unwrap();
            greeting
        })
        .await;
        assert_eq!(&after, b"220 hello\r\n");

        // "Aladdin:open sesame" is the example of RFC 7617.
        let request = b"CONNECT [2001:db8::7]:990 HTTP/1.1\r\nHost: [2001:db8::7]:990\r\nProxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n\r\n";
        let script = vec![(request.to_vec(), b"HTTP/1.0 200 OK\r\n\r\n".to_vec())];
        let with_password = tunnel(TunnelKind::Http, "Aladdin", "open sesame");
        run(script, async |mut stream| {
            open(&mut stream, &with_password, "2001:db8::7", 990).await
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn http_refusals() {
        let request = b"CONNECT h:21 HTTP/1.1\r\nHost: h:21\r\n\r\n".to_vec();
        let plain = tunnel(TunnelKind::Http, "", "");
        let answer = async |answer: &[u8]| {
            let script = vec![(request.clone(), answer.to_vec())];
            run(script, async |mut stream| {
                open(&mut stream, &plain, "h", 21).await
            })
            .await
            .unwrap_err()
        };
        assert!(matches!(
            answer(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n").await,
            ProxyError::Authentication
        ));
        let forbidden = answer(b"HTTP/1.1 403 Forbidden\r\nX: y\r\n\r\n").await;
        assert!(
            forbidden.to_string().contains("403 Forbidden"),
            "{forbidden}"
        );
        assert!(matches!(
            answer(b"SSH-2.0-OpenSSH\r\n\r\n").await,
            ProxyError::Protocol(_)
        ));
        assert!(matches!(
            answer(b"HTTP/1.1 abc\r\n\r\n").await,
            ProxyError::Protocol(_)
        ));

        // Active mode cannot go through an HTTP proxy, and says so.
        let (mut ours, _theirs) = duplex(64);
        let error = listen(&mut ours, &plain, "h", 21).await.unwrap_err();
        assert!(error.to_string().contains("passive"));
    }

    #[tokio::test]
    async fn nothing_can_be_smuggled_into_the_request() {
        let (mut ours, _theirs) = duplex(64);
        let plain = tunnel(TunnelKind::Http, "", "");
        let error = open(&mut ours, &plain, "h\r\nX-Injected: 1", 21)
            .await
            .unwrap_err();
        assert!(matches!(error, ProxyError::Unsupported(_)));
        let user = tunnel(TunnelKind::Http, "me\r\n", "x");
        assert!(matches!(
            open(&mut ours, &user, "h", 21).await.unwrap_err(),
            ProxyError::Unsupported(_)
        ));

        // SOCKS fields are length-prefixed or NUL-terminated.
        let long = "x".repeat(256);
        let socks5 = tunnel(TunnelKind::Socks5, "", "");
        let (ours, theirs) = duplex(64);
        let proxy = tokio::spawn(proxy_side(theirs, vec![(vec![5, 1, 0], vec![5, 0])]));
        let mut ours = ours;
        assert!(matches!(
            open(&mut ours, &socks5, &long, 21).await.unwrap_err(),
            ProxyError::Unsupported(_)
        ));
        proxy.await.unwrap();
        let (mut ours, _theirs) = duplex(64);
        let socks4a = tunnel(TunnelKind::Socks4a, "me\0root", "");
        assert!(matches!(
            open(&mut ours, &socks4a, "h", 21).await.unwrap_err(),
            ProxyError::Unsupported(_)
        ));
    }

    #[test]
    fn base64_matches_the_rfc_vectors() {
        // RFC 4648, section 10.
        for (plain, encoded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), encoded, "{plain}");
        }
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }

    #[test]
    fn the_password_is_not_printed() {
        let tunnel = tunnel(TunnelKind::Socks5, "me", "hunter2");
        assert!(!format!("{tunnel:?}").contains("hunter2"));
    }

    #[tokio::test]
    async fn a_proxy_that_hangs_up_has_refused() {
        // OpenSSH's dynamic forwarding closes the connection when it cannot
        // reach the target, without a word.
        for kind in [TunnelKind::Socks4, TunnelKind::Socks5, TunnelKind::Http] {
            let (mut ours, theirs) = duplex(4096);
            let hang_up = tokio::spawn(async move {
                let mut theirs = theirs;
                let mut seen = [0u8; 3];
                let _ = theirs.read_exact(&mut seen).await;
                drop(theirs);
            });
            let error = open(&mut ours, &tunnel(kind, "", ""), "192.0.2.7", 21)
                .await
                .unwrap_err();
            assert!(
                matches!(&error, ProxyError::Refused(reason) if reason.contains("without answering")),
                "{kind:?}: {error:?}"
            );
            hang_up.await.unwrap();
        }
    }

    #[tokio::test]
    async fn http_401_is_a_matter_of_credentials_too() {
        let request = b"CONNECT h:21 HTTP/1.1\r\nHost: h:21\r\n\r\n".to_vec();
        let script = vec![(request, b"HTTP/1.1 401 Unauthorized\r\n\r\n".to_vec())];
        let plain = tunnel(TunnelKind::Http, "", "");
        let error = run(script, async |mut stream| {
            open(&mut stream, &plain, "h", 21).await
        })
        .await
        .unwrap_err();
        assert!(matches!(error, ProxyError::Authentication));
    }
}
