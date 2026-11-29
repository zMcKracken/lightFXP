// SPDX-License-Identifier: GPL-3.0-or-later

//! The session through proxies, with the proxies and the FTP server running
//! inside the test process.
//!
//! The proxies here are small stand-ins written for the tests. They check
//! that the session uses a proxy for every connection, data included, and
//! asks it by name. That the bytes on the wire are what real proxies expect
//! is checked against real ones in the Docker lab, and byte by byte against
//! the RFCs in `lightfxp_net::proxy`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use lightfxp_ftp::{
    DataMode, Destination, FtpError, FtpProxy, FtpProxyKind, Security, Session, SessionOptions,
    Silent,
};
use lightfxp_net::{ProxyError, Tunnel, TunnelKind};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

async fn start_server(root: PathBuf) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let root = root.clone();
            let server = libunftp::ServerBuilder::new(Box::new(move || {
                unftp_sbe_fs::Filesystem::new(root.clone()).unwrap()
            }))
            .active_passive_mode(libunftp::options::ActivePassiveMode::ActiveAndPassive)
            .build()
            .unwrap();
            tokio::spawn(async move {
                let _ = server.service(stream).await;
            });
        }
    });
    address
}

/// What a stand-in proxy was asked for: `connect host:port` or `bind host:port`.
type Asked = Arc<Mutex<Vec<String>>>;

async fn splice(mut client: TcpStream, mut target: TcpStream) {
    let _ = tokio::io::copy_bidirectional(&mut client, &mut target).await;
}

/// A SOCKS 5 proxy that wants the user `me` with the password `pw` when
/// `with_password`, and nothing otherwise.
async fn socks5_proxy(with_password: bool) -> (SocketAddr, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Asked::default();
    let log = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut client, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let mut head = [0u8; 2];
                client.read_exact(&mut head).await.ok()?;
                let mut methods = vec![0u8; usize::from(head[1])];
                client.read_exact(&mut methods).await.ok()?;
                if with_password {
                    if !methods.contains(&2) {
                        client.write_all(&[5, 0xff]).await.ok()?;
                        return None;
                    }
                    client.write_all(&[5, 2]).await.ok()?;
                    let mut version_and_length = [0u8; 2];
                    client.read_exact(&mut version_and_length).await.ok()?;
                    let mut user = vec![0u8; usize::from(version_and_length[1])];
                    client.read_exact(&mut user).await.ok()?;
                    let length = client.read_u8().await.ok()?;
                    let mut password = vec![0u8; usize::from(length)];
                    client.read_exact(&mut password).await.ok()?;
                    let good = user == b"me" && password == b"pw";
                    client.write_all(&[1, u8::from(!good)]).await.ok()?;
                    if !good {
                        return None;
                    }
                } else {
                    client.write_all(&[5, 0]).await.ok()?;
                }
                let mut request = [0u8; 4];
                client.read_exact(&mut request).await.ok()?;
                let host = match request[3] {
                    1 => {
                        let mut octets = [0u8; 4];
                        client.read_exact(&mut octets).await.ok()?;
                        std::net::Ipv4Addr::from(octets).to_string()
                    }
                    3 => {
                        let length = client.read_u8().await.ok()?;
                        let mut name = vec![0u8; usize::from(length)];
                        client.read_exact(&mut name).await.ok()?;
                        String::from_utf8(name).ok()?
                    }
                    _ => return None,
                };
                let port = client.read_u16().await.ok()?;
                let reply = |code: u8, address: SocketAddr| {
                    let SocketAddr::V4(v4) = address else {
                        panic!("the stand-in only does IPv4");
                    };
                    let mut bytes = vec![5, code, 0, 1];
                    bytes.extend_from_slice(&v4.ip().octets());
                    bytes.extend_from_slice(&v4.port().to_be_bytes());
                    bytes
                };
                let nowhere: SocketAddr = "0.0.0.0:0".parse().unwrap();
                match request[1] {
                    1 => {
                        log.lock().unwrap().push(format!("connect {host}:{port}"));
                        let Ok(target) = TcpStream::connect((host.as_str(), port)).await else {
                            client.write_all(&reply(5, nowhere)).await.ok()?;
                            return None;
                        };
                        client.write_all(&reply(0, nowhere)).await.ok()?;
                        splice(client, target).await;
                    }
                    2 => {
                        log.lock().unwrap().push(format!("bind {host}:{port}"));
                        let waiting = TcpListener::bind("127.0.0.1:0").await.ok()?;
                        client
                            .write_all(&reply(0, waiting.local_addr().ok()?))
                            .await
                            .ok()?;
                        let (target, from) = waiting.accept().await.ok()?;
                        client.write_all(&reply(0, from)).await.ok()?;
                        splice(client, target).await;
                    }
                    _ => {}
                }
                Some(())
            });
        }
    });
    (address, asked)
}

/// A SOCKS 4 and 4a proxy.
async fn socks4_proxy() -> (SocketAddr, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Asked::default();
    let log = asked.clone();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let mut client = BufReader::new(client);
                let mut head = [0u8; 8];
                client.read_exact(&mut head).await.ok()?;
                let port = u16::from_be_bytes([head[2], head[3]]);
                let mut user = Vec::new();
                client.read_until(0, &mut user).await.ok()?;
                let host = if head[4..7] == [0, 0, 0] && head[7] != 0 {
                    let mut name = Vec::new();
                    client.read_until(0, &mut name).await.ok()?;
                    name.pop();
                    String::from_utf8(name).ok()?
                } else {
                    std::net::Ipv4Addr::new(head[4], head[5], head[6], head[7]).to_string()
                };
                let reply = |code: u8, address: SocketAddr| {
                    let SocketAddr::V4(v4) = address else {
                        panic!("the stand-in only does IPv4");
                    };
                    let mut bytes = vec![0, code];
                    bytes.extend_from_slice(&v4.port().to_be_bytes());
                    bytes.extend_from_slice(&v4.ip().octets());
                    bytes
                };
                let nowhere: SocketAddr = "0.0.0.0:0".parse().unwrap();
                let mut client = client.into_inner();
                match head[1] {
                    1 => {
                        log.lock().unwrap().push(format!("connect {host}:{port}"));
                        let Ok(target) = TcpStream::connect((host.as_str(), port)).await else {
                            client.write_all(&reply(91, nowhere)).await.ok()?;
                            return None;
                        };
                        client.write_all(&reply(90, nowhere)).await.ok()?;
                        splice(client, target).await;
                    }
                    2 => {
                        log.lock().unwrap().push(format!("bind {host}:{port}"));
                        let waiting = TcpListener::bind("127.0.0.1:0").await.ok()?;
                        // "0.0.0.0" for the address: "the same as the proxy's".
                        let listening = SocketAddr::new(
                            "0.0.0.0".parse().unwrap(),
                            waiting.local_addr().ok()?.port(),
                        );
                        client.write_all(&reply(90, listening)).await.ok()?;
                        let (target, from) = waiting.accept().await.ok()?;
                        client.write_all(&reply(90, from)).await.ok()?;
                        splice(client, target).await;
                    }
                    _ => {}
                }
                Some(())
            });
        }
    });
    (address, asked)
}

/// An HTTP proxy that tunnels with `CONNECT`.
async fn http_proxy() -> (SocketAddr, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Asked::default();
    let log = asked.clone();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let log = log.clone();
            tokio::spawn(async move {
                let mut client = BufReader::new(client);
                let mut request = String::new();
                client.read_line(&mut request).await.ok()?;
                loop {
                    let mut header = String::new();
                    client.read_line(&mut header).await.ok()?;
                    if header == "\r\n" || header.is_empty() {
                        break;
                    }
                }
                let target = request
                    .strip_prefix("CONNECT ")?
                    .split(' ')
                    .next()?
                    .to_owned();
                log.lock().unwrap().push(format!("connect {target}"));
                let mut client = client.into_inner();
                let Ok(upstream) = TcpStream::connect(target.as_str()).await else {
                    client
                        .write_all(b"HTTP/1.1 502 Bad Gateway\r\n\r\n")
                        .await
                        .ok()?;
                    return None;
                };
                client
                    .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .await
                    .ok()?;
                splice(client, upstream).await;
                Some(())
            });
        }
    });
    (address, asked)
}

fn through(kind: TunnelKind, proxy: SocketAddr, user: &str, password: &str) -> SessionOptions {
    SessionOptions {
        proxy: Some(Tunnel {
            kind,
            host: "127.0.0.1".to_owned(),
            port: proxy.port(),
            user: user.to_owned(),
            password: password.to_owned(),
        }),
        ..SessionOptions::default()
    }
}

async fn log_in(host: &str, port: u16, options: SessionOptions) -> Result<Session, FtpError> {
    let mut session =
        Session::connect(host, port, Security::None, options, Arc::new(Silent)).await?;
    session.login("tester", "not-a-real-password", None).await?;
    session.negotiate().await?;
    Ok(session)
}

/// Lists, uploads and downloads, and returns what the listing showed.
async fn exercise(session: &mut Session) -> Vec<String> {
    let content: Vec<u8> = (0..150_000u32)
        .map(|index| index.to_le_bytes()[0] ^ 0x5a)
        .collect();
    session.store("up.bin", 0, &mut &content[..]).await.unwrap();
    let listing = session.list(None).await.unwrap();
    let mut back = Vec::new();
    session.retrieve("up.bin", 0, &mut back).await.unwrap();
    assert_eq!(back, content);
    let mut names: Vec<String> = listing
        .entries
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn every_kind_of_tunnel_carries_control_and_data() {
    for kind in [
        TunnelKind::Socks4,
        TunnelKind::Socks4a,
        TunnelKind::Socks5,
        TunnelKind::Http,
    ] {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("there.txt"), b"x").unwrap();
        let server = start_server(root.path().to_owned()).await;
        let (proxy, asked) = match kind {
            TunnelKind::Socks4 | TunnelKind::Socks4a => socks4_proxy().await,
            TunnelKind::Socks5 => socks5_proxy(false).await,
            TunnelKind::Http => http_proxy().await,
        };

        // The server is named, not addressed, so that who resolves the name shows.
        let mut session = log_in("localhost", server.port(), through(kind, proxy, "", ""))
            .await
            .unwrap();
        assert_eq!(
            exercise(&mut session).await,
            ["there.txt", "up.bin"],
            "{kind:?}"
        );

        let asked = asked.lock().unwrap().clone();
        assert!(
            asked.len() >= 4,
            "{kind:?}: control and three data connections went through: {asked:?}"
        );
        let control = &asked[0];
        if kind == TunnelKind::Socks4 {
            // SOCKS 4 cannot carry a name: it was resolved here.
            assert_eq!(control, &format!("connect 127.0.0.1:{}", server.port()));
        } else {
            assert_eq!(
                control,
                &format!("connect localhost:{}", server.port()),
                "{kind:?}: the proxy resolves the name"
            );
        }
        assert!(
            asked.iter().all(|request| request.starts_with("connect ")),
            "{kind:?}: {asked:?}"
        );
        assert!(
            asked[1..]
                .iter()
                .all(|request| !request.ends_with(&format!(":{}", server.port()))),
            "data ports differ"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn socks5_with_a_password() {
    let root = tempfile::tempdir().unwrap();
    let server = start_server(root.path().to_owned()).await;
    let (proxy, _) = socks5_proxy(true).await;

    let mut session = log_in(
        "127.0.0.1",
        server.port(),
        through(TunnelKind::Socks5, proxy, "me", "pw"),
    )
    .await
    .unwrap();
    assert_eq!(exercise(&mut session).await, ["up.bin"]);

    for (user, password) in [("me", "wrong"), ("", "")] {
        let refused = log_in(
            "127.0.0.1",
            server.port(),
            through(TunnelKind::Socks5, proxy, user, password),
        )
        .await;
        assert!(
            matches!(refused, Err(FtpError::Proxy(ProxyError::Authentication))),
            "{user:?}: {refused:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn active_mode_goes_through_socks_and_not_through_http() {
    for kind in [TunnelKind::Socks4, TunnelKind::Socks5] {
        let root = tempfile::tempdir().unwrap();
        let server = start_server(root.path().to_owned()).await;
        let (proxy, asked) = match kind {
            TunnelKind::Socks5 => socks5_proxy(false).await,
            _ => socks4_proxy().await,
        };
        let options = SessionOptions {
            data_mode: DataMode::Active,
            ..through(kind, proxy, "", "")
        };
        let mut session = log_in("127.0.0.1", server.port(), options).await.unwrap();
        assert_eq!(exercise(&mut session).await, ["up.bin"], "{kind:?}");
        let asked = asked.lock().unwrap().clone();
        let binds = asked
            .iter()
            .filter(|request| request.starts_with("bind "))
            .count();
        assert_eq!(
            binds, 3,
            "{kind:?}: the proxy listened for each data connection: {asked:?}"
        );
        assert!(
            asked
                .iter()
                .any(|request| *request == format!("bind 127.0.0.1:{}", server.port()))
        );
    }

    let root = tempfile::tempdir().unwrap();
    let server = start_server(root.path().to_owned()).await;
    let (proxy, _) = http_proxy().await;
    let options = SessionOptions {
        data_mode: DataMode::Active,
        ..through(TunnelKind::Http, proxy, "", "")
    };
    let mut session = log_in("127.0.0.1", server.port(), options).await.unwrap();
    let refused = session.list(None).await.unwrap_err();
    assert!(refused.to_string().contains("passive"), "{refused}");
    // The control connection is none the worse for it.
    session.noop().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_that_cannot_reach_the_server_says_so() {
    for kind in [TunnelKind::Socks4, TunnelKind::Socks5, TunnelKind::Http] {
        let (proxy, _) = match kind {
            TunnelKind::Socks5 => socks5_proxy(false).await,
            TunnelKind::Http => http_proxy().await,
            _ => socks4_proxy().await,
        };
        // Nothing listens on port 1.
        let refused = log_in("127.0.0.1", 1, through(kind, proxy, "", "")).await;
        assert!(
            matches!(refused, Err(FtpError::Proxy(ProxyError::Refused(_)))),
            "{kind:?}: {refused:?}"
        );
    }
    // And a proxy that is not there at all.
    let dead: SocketAddr = "127.0.0.1:1".parse().unwrap();
    let refused = log_in("127.0.0.1", 21, through(TunnelKind::Socks5, dead, "", "")).await;
    assert!(matches!(refused, Err(FtpError::Io(_))), "{refused:?}");
}

// ---- FTP proxies ---------------------------------------------------------------

/// An FTP server that checks it is sent exactly these lines, answering each
/// with the code given.
async fn scripted_ftp(
    script: Vec<(&'static str, &'static str)>,
) -> (SocketAddr, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let served = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        stream
            .get_mut()
            .write_all(b"220 firewall ready\r\n")
            .await
            .unwrap();
        for (expected, answer) in script {
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            assert_eq!(line.trim_end(), expected);
            stream
                .get_mut()
                .write_all(format!("{answer}\r\n").as_bytes())
                .await
                .unwrap();
        }
    });
    (address, served)
}

async fn login_through(
    kind: FtpProxyKind,
    proxy_user: &str,
    account: Option<&str>,
    script: Vec<(&'static str, &'static str)>,
) -> Result<u16, FtpError> {
    let (address, served) = scripted_ftp(script).await;
    let mut session = Session::connect(
        "127.0.0.1",
        address.port(),
        Security::None,
        SessionOptions::default(),
        Arc::new(Silent),
    )
    .await
    .unwrap();
    let proxy = FtpProxy {
        kind,
        host: "127.0.0.1".to_owned(),
        port: address.port(),
        user: proxy_user.to_owned(),
        password: "fwpass".to_owned(),
    };
    let site = Destination {
        host: "ftp.example.org",
        port: 2121,
        user: "me",
        password: "secret",
    };
    let outcome = session
        .login_through(&proxy, site, account)
        .await
        .map(|reply| reply.code().get());
    served.await.unwrap();
    outcome
}

#[tokio::test]
async fn every_ftp_proxy_type_logs_in_with_its_own_sequence() {
    use FtpProxyKind::{
        CheckPoint, Novell, Open, ProxyUserHost, SiteHostColonPort, SiteHostPort,
        SiteUserHostColonPort, SiteUserHostPort, UserHostColonPort, UserHostPort,
        UserHostProxyUser,
    };
    let own = [
        ("USER fw", "331 password"),
        ("PASS fwpass", "230 proxy login ok"),
    ];
    let user_pass = [
        ("USER me", "331 password"),
        ("PASS secret", "230 logged in"),
    ];
    let cases: Vec<(FtpProxyKind, Vec<(&str, &str)>)> = vec![
        (
            CheckPoint,
            vec![
                ("USER me@fw@ftp.example.org", "331 password"),
                ("PASS secret@fwpass", "230 logged in"),
            ],
        ),
        (
            Open,
            [
                &own[..],
                &[("OPEN ftp.example.org:2121", "220 connected")],
                &user_pass[..],
            ]
            .concat(),
        ),
        (
            SiteHostPort,
            [
                &own[..],
                &[("SITE ftp.example.org 2121", "220 connected")],
                &user_pass[..],
            ]
            .concat(),
        ),
        (
            SiteHostColonPort,
            [
                &own[..],
                &[("SITE ftp.example.org:2121", "220 connected")],
                &user_pass[..],
            ]
            .concat(),
        ),
        (
            SiteUserHostPort,
            [
                &own[..],
                &[
                    ("SITE me@ftp.example.org 2121", "331 password"),
                    ("PASS secret", "230 logged in"),
                ],
            ]
            .concat(),
        ),
        (
            SiteUserHostColonPort,
            [
                &own[..],
                &[
                    ("SITE me@ftp.example.org:2121", "331 password"),
                    ("PASS secret", "230 logged in"),
                ],
            ]
            .concat(),
        ),
        (
            UserHostPort,
            vec![
                ("USER me@ftp.example.org 2121", "331 password"),
                ("PASS secret", "230 logged in"),
            ],
        ),
        (
            UserHostColonPort,
            vec![
                ("USER me@ftp.example.org:2121", "331 password"),
                ("PASS secret", "230 logged in"),
            ],
        ),
        (
            UserHostProxyUser,
            vec![
                ("USER me@ftp.example.org fw", "331 password"),
                ("PASS secret", "230 logged in"),
            ],
        ),
        (
            ProxyUserHost,
            [
                &[
                    ("USER fw@ftp.example.org", "331 password"),
                    ("PASS fwpass", "220 connected"),
                ],
                &user_pass[..],
            ]
            .concat(),
        ),
        (
            Novell,
            vec![
                ("USER fw@me@ftp.example.org", "331 password"),
                ("PASS fwpass@secret", "230 logged in"),
            ],
        ),
    ];
    assert_eq!(cases.len(), FtpProxyKind::ALL.len());
    for (kind, script) in cases {
        assert_eq!(
            login_through(kind, "fw", None, script).await.unwrap(),
            230,
            "{kind:?}"
        );
    }
}

#[tokio::test]
async fn ftp_proxy_logins_that_do_not_go_by_the_book() {
    // Let in on the name alone: the password nobody asked for is not sent.
    let script = vec![("USER me@ftp.example.org:2121", "230 no password needed")];
    assert_eq!(
        login_through(FtpProxyKind::UserHostColonPort, "", None, script)
            .await
            .unwrap(),
        230
    );

    // An account is asked for and given.
    let script = vec![
        ("USER me@ftp.example.org fw", "331 password"),
        ("PASS secret", "332 account"),
        ("ACCT fwpass", "230 logged in"),
    ];
    assert_eq!(
        login_through(
            FtpProxyKind::UserHostProxyUser,
            "fw",
            Some("fwpass"),
            script
        )
        .await
        .unwrap(),
        230
    );

    // An account is asked for and there is none to give.
    let script = vec![
        ("USER me@ftp.example.org fw", "331 password"),
        ("PASS secret", "332 account"),
    ];
    let refused = login_through(FtpProxyKind::UserHostProxyUser, "fw", None, script)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, FtpError::Rejected { code: 332, .. }),
        "{refused:?}"
    );

    // The proxy refuses to go there.
    let script = vec![(
        "OPEN ftp.example.org:2121",
        "421 cannot connect to ftp.example.org",
    )];
    let refused = login_through(FtpProxyKind::Open, "", None, script)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, FtpError::Rejected { code: 421, .. }),
        "{refused:?}"
    );

    // The site refuses the password.
    let script = vec![
        ("USER me@ftp.example.org:2121", "331 password"),
        ("PASS secret", "530 login incorrect"),
    ];
    let refused = login_through(FtpProxyKind::UserHostColonPort, "", None, script)
        .await
        .unwrap_err();
    assert!(
        matches!(refused, FtpError::Rejected { code: 530, .. }),
        "{refused:?}"
    );
    assert!(
        !refused.to_string().contains("secret"),
        "the password is not in the error: {refused}"
    );
}
