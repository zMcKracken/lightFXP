// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Copy URL": the address of a file on a site, as something to
//! paste elsewhere. Never with a user name or a password in it.

use lightfxp_engine::{ConnectionSpec, Protection};

/// What the addresses of the files of one connection start with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlBase {
    /// `ftp`, `ftpes`, `ftps` or `sftp`.
    pub scheme: &'static str,
    /// The host connected to.
    pub host: String,
    /// The port, when it is not the usual one for the scheme.
    pub port: Option<u16>,
    /// FlashFXP "Copy URL - Mapping: HTTP URL": what the web address of
    /// the site's web root is. Empty for no mapping.
    pub http_url: String,
    /// FlashFXP "Copy URL - Mapping: Server Web Root Path": the folder of
    /// the site that the web address above shows.
    pub http_root: String,
}

impl UrlBase {
    /// Whether this is the connection an address of that scheme's usual
    /// kind leads to: the same host, whatever the case, and the same port.
    #[must_use]
    pub fn is_at(&self, host: &str, port: u16) -> bool {
        let usual = match self.scheme {
            "sftp" => 22,
            "ftps" => 990,
            _ => 21,
        };
        self.host.eq_ignore_ascii_case(host) && self.port.unwrap_or(usual) == port
    }

    /// What a connection's addresses start with.
    #[must_use]
    pub fn of(spec: &ConnectionSpec) -> Self {
        let (scheme, usual) = match (&spec.sftp, spec.protection) {
            (Some(_), _) => ("sftp", 22),
            (None, Protection::None) => ("ftp", 21),
            (None, Protection::Explicit(_)) => ("ftpes", 21),
            (None, Protection::Implicit) => ("ftps", 990),
        };
        let (host, port) = spec.endpoints.first().cloned().unwrap_or_default();
        Self {
            scheme,
            host,
            port: (port != usual).then_some(port),
            http_url: spec.options.http_url.trim().to_owned(),
            http_root: spec.options.http_root_path.trim().to_owned(),
        }
    }

    /// The address of `name` in `folder`. With a mapping, a file under the
    /// web root gets its web address; anything else its address on the site.
    #[must_use]
    pub fn url_of(&self, folder: &str, name: &str) -> String {
        let path = format!("{}/{name}", folder.trim_end_matches('/'));
        if !self.http_url.is_empty() {
            let root = self.http_root.trim_end_matches('/');
            // Under the root means the root itself or something after a
            // slash: `/www2/x` is not under `/www`.
            let below = path
                .strip_prefix(root)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'));
            if let Some(rest) = below {
                return format!("{}{}", self.http_url.trim_end_matches('/'), encode(rest));
            }
        }
        // An IPv6 address goes in brackets.
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        let port = self
            .port
            .map_or_else(String::new, |port| format!(":{port}"));
        format!("{}://{host}{port}{}", self.scheme, encode(&path))
    }
}

/// Percent-encodes a path, leaving the slashes between its parts alone.
fn encode(path: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(scheme: &'static str, port: Option<u16>) -> UrlBase {
        UrlBase {
            scheme,
            host: "files.example.net".to_owned(),
            port,
            http_url: String::new(),
            http_root: String::new(),
        }
    }

    #[test]
    fn the_address_on_the_site_names_scheme_host_and_path_and_never_who_logs_in() {
        assert_eq!(
            base("ftp", None).url_of("/pub/docs", "read me.txt"),
            "ftp://files.example.net/pub/docs/read%20me.txt"
        );
        assert_eq!(
            base("ftpes", Some(2121)).url_of("/", "a.bin"),
            "ftpes://files.example.net:2121/a.bin"
        );
        // What is not plain ASCII, and what would mean something in an
        // address, is written out byte by byte.
        assert_eq!(
            base("sftp", None).url_of("/home/tester", "città #1?.txt"),
            "sftp://files.example.net/home/tester/citt%C3%A0%20%231%3F.txt"
        );
        let v6 = UrlBase {
            host: "2001:db8::1".to_owned(),
            ..base("ftps", Some(1990))
        };
        assert_eq!(v6.url_of("/", "a"), "ftps://[2001:db8::1]:1990/a");
    }

    #[test]
    fn a_mapping_gives_what_is_under_the_web_root_its_web_address() {
        let mapped = UrlBase {
            http_url: "https://www.example.net/files/".to_owned(),
            http_root: "/var/www/".to_owned(),
            ..base("ftp", None)
        };
        assert_eq!(
            mapped.url_of("/var/www/img", "logo 1.png"),
            "https://www.example.net/files/img/logo%201.png"
        );
        assert_eq!(
            mapped.url_of("/var/www", "index.html"),
            "https://www.example.net/files/index.html"
        );
        // Not under the root, however alike the names.
        assert_eq!(
            mapped.url_of("/var/www2", "index.html"),
            "ftp://files.example.net/var/www2/index.html"
        );
        assert_eq!(
            mapped.url_of("/home", "notes.txt"),
            "ftp://files.example.net/home/notes.txt"
        );
        // An empty root is the top of the site.
        let whole = UrlBase {
            http_url: "http://example.net".to_owned(),
            ..base("ftp", None)
        };
        assert_eq!(whole.url_of("/a", "b"), "http://example.net/a/b");
    }
}
