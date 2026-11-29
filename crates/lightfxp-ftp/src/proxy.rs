// SPDX-License-Identifier: GPL-3.0-or-later

//! FTP proxies: firewalls that speak FTP themselves and are told, during
//! the login, which site to pass the connection on to.
//!
//! FlashFXP knows eleven fixed ways of telling them (its proxy types 5 to
//! 15). Each is a short sequence of commands; this module writes them out.
//! The proxies that carry any kind of connection (SOCKS, HTTP) are in
//! `lightfxp_net::proxy`.

use crate::command::Command;
use crate::error::FtpError;

/// The way an FTP proxy is told where to connect, numbered as in FlashFXP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FtpProxyKind {
    /// 5: `CheckPoint` Firewall 1.
    CheckPoint,
    /// 6: `OPEN ftp-host:ftp-port`.
    Open,
    /// 7: `SITE ftp-host ftp-port`.
    SiteHostPort,
    /// 8: `SITE ftp-host:ftp-port`.
    SiteHostColonPort,
    /// 9: `SITE ftp-user@ftp-host ftp-port`.
    SiteUserHostPort,
    /// 10: `SITE ftp-user@ftp-host:ftp-port`.
    SiteUserHostColonPort,
    /// 11: `USER ftp-user@ftp-host ftp-port`.
    UserHostPort,
    /// 12: `USER ftp-user@ftp-host:ftp-port`.
    UserHostColonPort,
    /// 13: `USER ftp-user@ftp-host proxy-user`.
    UserHostProxyUser,
    /// 14: `USER proxy-user@ftp-host`.
    ProxyUserHost,
    /// 15: Novell Border Manager.
    Novell,
}

impl FtpProxyKind {
    /// Every kind, in FlashFXP's order.
    pub const ALL: [Self; 11] = [
        Self::CheckPoint,
        Self::Open,
        Self::SiteHostPort,
        Self::SiteHostColonPort,
        Self::SiteUserHostPort,
        Self::SiteUserHostColonPort,
        Self::UserHostPort,
        Self::UserHostColonPort,
        Self::UserHostProxyUser,
        Self::ProxyUserHost,
        Self::Novell,
    ];

    /// The kind FlashFXP gives this number, 5 to 15.
    #[must_use]
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number.checked_sub(5)?)).copied()
    }

    /// FlashFXP's number for this kind.
    #[must_use]
    pub fn number(self) -> u8 {
        let index = Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0);
        5 + u8::try_from(index).unwrap_or(0)
    }
}

/// An FTP proxy and how to log in to it.
#[derive(Clone, PartialEq, Eq)]
pub struct FtpProxy {
    /// How it is told where to connect.
    pub kind: FtpProxyKind,
    /// Where the proxy is.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// The user name on the proxy. Empty for none.
    pub user: String,
    /// The password on the proxy.
    pub password: String,
}

// The password must not end up in a log or an error message.
impl std::fmt::Debug for FtpProxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FtpProxy")
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// The site behind the proxy and the login on it.
#[derive(Clone, Copy)]
pub struct Destination<'a> {
    /// The site's host.
    pub host: &'a str,
    /// The site's port.
    pub port: u16,
    /// The user name on the site.
    pub user: &'a str,
    /// The password on the site.
    pub password: &'a str,
}

/// The commands that log in to `site` through `proxy`, in order.
///
/// The types that first name the site and then log in to it (6 to 10) are
/// preceded by a login on the proxy itself when the proxy has a user name:
/// FlashFXP's help shows only the part about the site, and firewalls of
/// this kind do ask for their own login first.
pub fn script(proxy: &FtpProxy, site: Destination<'_>) -> Result<Vec<Command>, FtpError> {
    let Destination {
        host,
        port,
        user,
        password,
    } = site;
    let (proxy_user, proxy_password) = (proxy.user.as_str(), proxy.password.as_str());
    let plain = |verb: &str, argument: String| Command::with_argument(verb, argument);
    let secret = |verb: &str, argument: String| Command::secret(verb, argument);

    let mut commands = Vec::new();
    let names_the_site_first = matches!(
        proxy.kind,
        FtpProxyKind::Open
            | FtpProxyKind::SiteHostPort
            | FtpProxyKind::SiteHostColonPort
            | FtpProxyKind::SiteUserHostPort
            | FtpProxyKind::SiteUserHostColonPort
    );
    if names_the_site_first && !proxy_user.is_empty() {
        commands.push(plain("USER", proxy_user.to_owned())?);
        commands.push(secret("PASS", proxy_password.to_owned())?);
    }
    match proxy.kind {
        FtpProxyKind::CheckPoint => {
            commands.push(plain("USER", format!("{user}@{proxy_user}@{host}"))?);
            commands.push(secret("PASS", format!("{password}@{proxy_password}"))?);
        }
        FtpProxyKind::Open => {
            commands.push(plain("OPEN", format!("{host}:{port}"))?);
            commands.push(plain("USER", user.to_owned())?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::SiteHostPort => {
            commands.push(plain("SITE", format!("{host} {port}"))?);
            commands.push(plain("USER", user.to_owned())?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::SiteHostColonPort => {
            commands.push(plain("SITE", format!("{host}:{port}"))?);
            commands.push(plain("USER", user.to_owned())?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::SiteUserHostPort => {
            commands.push(plain("SITE", format!("{user}@{host} {port}"))?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::SiteUserHostColonPort => {
            commands.push(plain("SITE", format!("{user}@{host}:{port}"))?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::UserHostPort => {
            commands.push(plain("USER", format!("{user}@{host} {port}"))?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::UserHostColonPort => {
            commands.push(plain("USER", format!("{user}@{host}:{port}"))?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::UserHostProxyUser => {
            commands.push(plain("USER", format!("{user}@{host} {proxy_user}"))?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::ProxyUserHost => {
            commands.push(plain("USER", format!("{proxy_user}@{host}"))?);
            commands.push(secret("PASS", proxy_password.to_owned())?);
            commands.push(plain("USER", user.to_owned())?);
            commands.push(secret("PASS", password.to_owned())?);
        }
        FtpProxyKind::Novell => {
            commands.push(plain("USER", format!("{proxy_user}@{user}@{host}"))?);
            commands.push(secret("PASS", format!("{proxy_password}@{password}"))?);
        }
    }
    Ok(commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(kind: FtpProxyKind, proxy_user: &str) -> Vec<String> {
        let proxy = FtpProxy {
            kind,
            host: "fw.example.org".to_owned(),
            port: 21,
            user: proxy_user.to_owned(),
            password: "fwpass".to_owned(),
        };
        let site = Destination {
            host: "ftp.example.org",
            port: 2121,
            user: "me",
            password: "secret",
        };
        script(&proxy, site)
            .unwrap()
            .iter()
            .map(|command| {
                String::from_utf8(command.to_wire())
                    .unwrap()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn every_type_sends_what_flashfxp_documents() {
        use FtpProxyKind::{
            CheckPoint, Novell, Open, ProxyUserHost, SiteHostColonPort, SiteHostPort,
            SiteUserHostColonPort, SiteUserHostPort, UserHostColonPort, UserHostPort,
            UserHostProxyUser,
        };
        let expected: [(FtpProxyKind, &[&str]); 11] = [
            (
                CheckPoint,
                &["USER me@fw@ftp.example.org", "PASS secret@fwpass"],
            ),
            (
                Open,
                &["OPEN ftp.example.org:2121", "USER me", "PASS secret"],
            ),
            (
                SiteHostPort,
                &["SITE ftp.example.org 2121", "USER me", "PASS secret"],
            ),
            (
                SiteHostColonPort,
                &["SITE ftp.example.org:2121", "USER me", "PASS secret"],
            ),
            (
                SiteUserHostPort,
                &["SITE me@ftp.example.org 2121", "PASS secret"],
            ),
            (
                SiteUserHostColonPort,
                &["SITE me@ftp.example.org:2121", "PASS secret"],
            ),
            (
                UserHostPort,
                &["USER me@ftp.example.org 2121", "PASS secret"],
            ),
            (
                UserHostColonPort,
                &["USER me@ftp.example.org:2121", "PASS secret"],
            ),
            (
                UserHostProxyUser,
                &["USER me@ftp.example.org fw", "PASS secret"],
            ),
            (
                ProxyUserHost,
                &[
                    "USER fw@ftp.example.org",
                    "PASS fwpass",
                    "USER me",
                    "PASS secret",
                ],
            ),
            (
                Novell,
                &["USER fw@me@ftp.example.org", "PASS fwpass@secret"],
            ),
        ];
        for (kind, wanted) in expected {
            let got = lines(kind, "fw");
            // The proxy's own login, where there is one, comes first.
            let own_login = ["USER fw", "PASS fwpass"];
            let site_part = match kind {
                Open
                | SiteHostPort
                | SiteHostColonPort
                | SiteUserHostPort
                | SiteUserHostColonPort => {
                    assert_eq!(&got[..2], own_login, "{kind:?}");
                    &got[2..]
                }
                _ => &got[..],
            };
            assert_eq!(site_part, wanted, "{kind:?}");
        }
        assert_eq!(expected.len(), FtpProxyKind::ALL.len());
    }

    #[test]
    fn a_proxy_without_a_user_name_is_not_logged_in_to() {
        assert_eq!(
            lines(FtpProxyKind::Open, ""),
            ["OPEN ftp.example.org:2121", "USER me", "PASS secret"]
        );
        assert_eq!(
            lines(FtpProxyKind::SiteUserHostPort, ""),
            ["SITE me@ftp.example.org 2121", "PASS secret"]
        );
    }

    #[test]
    fn passwords_are_masked_in_the_log() {
        let proxy = FtpProxy {
            kind: FtpProxyKind::Novell,
            host: "fw".to_owned(),
            port: 21,
            user: "fw".to_owned(),
            password: "fwpass".to_owned(),
        };
        let site = Destination {
            host: "h",
            port: 21,
            user: "me",
            password: "secret",
        };
        for kind in FtpProxyKind::ALL {
            let proxy = FtpProxy {
                kind,
                ..proxy.clone()
            };
            for command in script(&proxy, site).unwrap() {
                let shown = command.display();
                assert!(
                    !shown.contains("secret") && !shown.contains("fwpass"),
                    "{kind:?}: {shown}"
                );
            }
        }
        assert!(!format!("{proxy:?}").contains("fwpass"));
    }

    #[test]
    fn numbers_follow_flashfxp() {
        assert_eq!(FtpProxyKind::from_number(5), Some(FtpProxyKind::CheckPoint));
        assert_eq!(FtpProxyKind::from_number(6), Some(FtpProxyKind::Open));
        assert_eq!(
            FtpProxyKind::from_number(12),
            Some(FtpProxyKind::UserHostColonPort)
        );
        assert_eq!(FtpProxyKind::from_number(15), Some(FtpProxyKind::Novell));
        for number in [0, 1, 4, 16, 255] {
            assert_eq!(FtpProxyKind::from_number(number), None, "{number}");
        }
        for kind in FtpProxyKind::ALL {
            assert_eq!(FtpProxyKind::from_number(kind.number()), Some(kind));
        }
    }

    #[test]
    fn a_line_break_in_any_field_is_refused() {
        let proxy = FtpProxy {
            kind: FtpProxyKind::UserHostColonPort,
            host: "fw".to_owned(),
            port: 21,
            user: String::new(),
            password: String::new(),
        };
        let site = Destination {
            host: "h\r\nDELE x",
            port: 21,
            user: "me",
            password: "p",
        };
        assert!(script(&proxy, site).is_err());
    }
}
