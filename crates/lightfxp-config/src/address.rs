// SPDX-License-Identifier: GPL-3.0-or-later

//! Site addresses, as typed in the quick-connect box or on the command line.
//!
//! ```text
//! ftp://user:password@host:port/path      no encryption
//! ftpes://user@host/path                  explicit TLS (AUTH TLS)
//! ftps://user@host:990/path               implicit TLS
//! sftp://user@host/path                   SFTP over SSH
//! ```

use std::fmt;

/// How to reach and protect a site, from the scheme of its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// `ftp://`: everything in the clear.
    Plain,
    /// `ftpes://`: explicit TLS.
    ExplicitTls,
    /// `ftps://`: implicit TLS.
    ImplicitTls,
    /// `sftp://`: SFTP over SSH.
    Sftp,
}

impl Scheme {
    /// The port used when the address names none.
    #[must_use]
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Plain | Self::ExplicitTls => 21,
            Self::ImplicitTls => 990,
            Self::Sftp => 22,
        }
    }
}

/// A parsed site address.
#[derive(Clone, PartialEq, Eq)]
pub struct Site {
    /// How the connection is protected.
    pub scheme: Scheme,
    /// The user name; `anonymous` when the address has none.
    pub user: String,
    /// Absent when the address has none: the caller looks elsewhere.
    pub password: Option<String>,
    /// Host name or address, without brackets.
    pub host: String,
    /// The port, defaulted from the scheme.
    pub port: u16,
    /// The path after the host, without its leading slash when relative
    /// semantics are wanted; empty when the address stops at the host.
    pub path: Vec<u8>,
}

// The password must not end up in an error message or a log.
impl fmt::Debug for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Site")
            .field("scheme", &self.scheme)
            .field("user", &self.user)
            .field("password", &self.password.as_ref().map(|_| "****"))
            .field("host", &self.host)
            .field("port", &self.port)
            .field("path", &String::from_utf8_lossy(&self.path))
            .finish()
    }
}

/// Why an address could not be understood.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SiteError {
    /// The scheme is missing or unknown.
    #[error("the address must start with ftp://, ftpes://, ftps:// or sftp://")]
    Scheme,
    /// There is no host.
    #[error("the address has no host name")]
    Host,
    /// The port is not a number between 0 and 65535.
    #[error("`{0}` is not a port number")]
    Port(String),
    /// A `%` is not followed by two hexadecimal digits, or the result is not valid text.
    #[error("invalid percent-encoding in the address")]
    Encoding,
}

impl Site {
    /// Parses an address. User name, password and path may be percent-encoded.
    pub fn parse(address: &str) -> Result<Self, SiteError> {
        let (scheme, rest) = [
            ("ftpes://", Scheme::ExplicitTls),
            ("ftps://", Scheme::ImplicitTls),
            ("sftp://", Scheme::Sftp),
            ("ftp://", Scheme::Plain),
        ]
        .into_iter()
        .find_map(|(prefix, scheme)| {
            let head = address.get(..prefix.len())?;
            head.eq_ignore_ascii_case(prefix)
                .then(|| (scheme, address.get(prefix.len()..).unwrap_or("")))
        })
        .ok_or(SiteError::Scheme)?;

        let (authority, path) = match rest.find('/') {
            Some(slash) => rest.split_at(slash),
            None => (rest, ""),
        };
        // The last `@` separates the credentials: passwords may contain one.
        let (credentials, endpoint) = match authority.rfind('@') {
            Some(at) => (authority.get(..at), authority.get(at + 1..).unwrap_or("")),
            None => (None, authority),
        };
        let (user, password) = match credentials {
            None => ("anonymous".to_owned(), None),
            Some(credentials) => match credentials.split_once(':') {
                Some((user, password)) => (decode_text(user)?, Some(decode_text(password)?)),
                None => (decode_text(credentials)?, None),
            },
        };

        let (host, port) = split_host_port(endpoint)?;
        if host.is_empty() {
            return Err(SiteError::Host);
        }
        let port = match port {
            Some(port) => port.parse().map_err(|_| SiteError::Port(port.to_owned()))?,
            None => scheme.default_port(),
        };
        Ok(Self {
            scheme,
            user,
            password,
            host: host.to_owned(),
            port,
            path: decode(path)?,
        })
    }

    /// The address without its password, for display and for history.
    #[must_use]
    pub fn without_password(&self) -> String {
        let scheme = match self.scheme {
            Scheme::Plain => "ftp",
            Scheme::ExplicitTls => "ftpes",
            Scheme::ImplicitTls => "ftps",
            Scheme::Sftp => "sftp",
        };
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let port = if self.port == self.scheme.default_port() {
            String::new()
        } else {
            format!(":{}", self.port)
        };
        format!(
            "{scheme}://{}@{host}{port}{}",
            encode(self.user.as_bytes()),
            encode(&self.path)
        )
    }

    /// The directory part and the last component of the path.
    #[must_use]
    pub fn split_path(&self) -> (&[u8], &[u8]) {
        match self.path.iter().rposition(|&byte| byte == b'/') {
            Some(0) => (b"/", self.path.get(1..).unwrap_or(&[])),
            Some(slash) => (
                self.path.get(..slash).unwrap_or(&[]),
                self.path.get(slash + 1..).unwrap_or(&[]),
            ),
            None => (&[], &self.path),
        }
    }
}

/// Splits `host:port`, with the host optionally an IPv6 address in brackets.
pub(crate) fn split_host_port(endpoint: &str) -> Result<(&str, Option<&str>), SiteError> {
    if let Some(rest) = endpoint.strip_prefix('[') {
        let (host, after) = rest.split_once(']').ok_or(SiteError::Host)?;
        return match after.strip_prefix(':') {
            Some(port) => Ok((host, Some(port))),
            None if after.is_empty() => Ok((host, None)),
            None => Err(SiteError::Host),
        };
    }
    Ok(match endpoint.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (endpoint, None),
    })
}

/// Percent-encodes everything that is not plainly safe in an address.
pub(crate) fn encode(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            text.push(char::from(byte));
        } else {
            let _ = write!(text, "%{byte:02X}");
        }
    }
    text
}

fn decode_text(text: &str) -> Result<String, SiteError> {
    String::from_utf8(decode(text)?).map_err(|_| SiteError::Encoding)
}

/// Undoes percent-encoding. The result is bytes: file names need not be UTF-8.
fn decode(text: &str) -> Result<Vec<u8>, SiteError> {
    let mut bytes = text.bytes();
    let mut decoded = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            decoded.push(byte);
            continue;
        }
        let pair = [
            bytes.next().ok_or(SiteError::Encoding)?,
            bytes.next().ok_or(SiteError::Encoding)?,
        ];
        let pair = std::str::from_utf8(&pair).map_err(|_| SiteError::Encoding)?;
        decoded.push(u8::from_str_radix(pair, 16).map_err(|_| SiteError::Encoding)?);
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_address() {
        let site = Site::parse("ftpes://tester:secret@one.lab.example:2121/site/incoming/file.bin")
            .unwrap();
        assert_eq!(site.scheme, Scheme::ExplicitTls);
        assert_eq!(
            (site.user.as_str(), site.password.as_deref()),
            ("tester", Some("secret"))
        );
        assert_eq!((site.host.as_str(), site.port), ("one.lab.example", 2121));
        assert_eq!(site.path, b"/site/incoming/file.bin");
        assert_eq!(
            site.split_path(),
            (&b"/site/incoming"[..], &b"file.bin"[..])
        );
    }

    #[test]
    fn defaults() {
        let plain = Site::parse("ftp://example.org").unwrap();
        assert_eq!(
            (plain.scheme, plain.port, plain.user.as_str()),
            (Scheme::Plain, 21, "anonymous")
        );
        assert_eq!((plain.password, plain.path.as_slice()), (None, &b""[..]));
        assert_eq!(Site::parse("ftps://example.org/").unwrap().port, 990);
        assert_eq!(
            Site::parse("FTPES://example.org").unwrap().scheme,
            Scheme::ExplicitTls
        );
        assert_eq!(
            Site::parse("ftp://user@example.org").unwrap().password,
            None
        );
    }

    #[test]
    fn sftp_addresses() {
        let site = Site::parse("sftp://me:secret@ssh.example.org/home/me/").unwrap();
        assert_eq!(site.scheme, Scheme::Sftp);
        assert_eq!((site.host.as_str(), site.port), ("ssh.example.org", 22));
        assert_eq!(site.password.as_deref(), Some("secret"));
        assert_eq!(
            site.without_password(),
            "sftp://me@ssh.example.org/home/me/"
        );
        assert_eq!(
            Site::parse("SFTP://me@ssh.example.org:2222").unwrap().port,
            2222
        );
        assert_eq!(Scheme::Sftp.default_port(), 22);
    }

    #[test]
    fn percent_encoding_and_awkward_passwords() {
        let site = Site::parse("ftp://us%40er:p%3Aa@ss%2Fword@host/dir/my%20file%FF.txt").unwrap();
        assert_eq!(site.user, "us@er");
        assert_eq!(site.password.as_deref(), Some("p:a@ss/word"));
        assert_eq!(site.host, "host");
        assert_eq!(site.path, b"/dir/my file\xff.txt");
    }

    #[test]
    fn ipv6_hosts() {
        let site = Site::parse("ftp://user@[2001:db8::1]:2121/x").unwrap();
        assert_eq!((site.host.as_str(), site.port), ("2001:db8::1", 2121));
        assert_eq!(Site::parse("ftp://[::1]").unwrap().port, 21);
    }

    #[test]
    fn path_splitting() {
        let split = |address: &str| {
            let site = Site::parse(address).unwrap();
            let (directory, name) = site.split_path();
            (
                String::from_utf8_lossy(directory).into_owned(),
                String::from_utf8_lossy(name).into_owned(),
            )
        };
        assert_eq!(split("ftp://h/file"), ("/".to_owned(), "file".to_owned()));
        assert_eq!(split("ftp://h/a/b/"), ("/a/b".to_owned(), String::new()));
        assert_eq!(split("ftp://h"), (String::new(), String::new()));
    }

    #[test]
    fn rejected_addresses() {
        assert_eq!(Site::parse("http://example.org"), Err(SiteError::Scheme));
        assert_eq!(Site::parse("example.org"), Err(SiteError::Scheme));
        assert_eq!(Site::parse("ftp://"), Err(SiteError::Host));
        assert_eq!(Site::parse("ftp://user@/path"), Err(SiteError::Host));
        assert_eq!(
            Site::parse("ftp://host:ftp"),
            Err(SiteError::Port("ftp".to_owned()))
        );
        assert_eq!(
            Site::parse("ftp://host:70000"),
            Err(SiteError::Port("70000".to_owned()))
        );
        assert_eq!(Site::parse("ftp://host/%zz"), Err(SiteError::Encoding));
        assert_eq!(Site::parse("ftp://host/%4"), Err(SiteError::Encoding));
        assert_eq!(Site::parse("ftp://[::1/x"), Err(SiteError::Host));
    }

    #[test]
    fn address_without_password_round_trips() {
        for address in [
            "ftpes://tester:secret@one.lab.example:2121/site/incoming/",
            "ftp://us%40er:p%3Aa@host/dir/my%20file%FF.txt",
            "ftps://user:pw@[2001:db8::1]/x",
            "ftp://example.org",
        ] {
            let site = Site::parse(address).unwrap();
            let shown = site.without_password();
            assert!(
                !shown.contains("secret") && !shown.contains("p%3Aa") && !shown.contains(":pw@"),
                "{shown}"
            );
            let again = Site::parse(&shown).unwrap();
            assert_eq!(again.password, None, "{shown}");
            assert_eq!(
                (
                    again.scheme,
                    &again.user,
                    &again.host,
                    again.port,
                    &again.path
                ),
                (site.scheme, &site.user, &site.host, site.port, &site.path),
                "{shown}"
            );
        }
        assert_eq!(
            Site::parse("ftps://u:p@host:990/a")
                .unwrap()
                .without_password(),
            "ftps://u@host/a"
        );
    }

    #[test]
    fn debug_output_hides_the_password() {
        let site = Site::parse("ftp://user:hunter2@host").unwrap();
        assert!(!format!("{site:?}").contains("hunter2"));
    }
}
