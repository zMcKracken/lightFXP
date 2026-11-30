// SPDX-License-Identifier: GPL-3.0-or-later

//! The sites of `Sites.dat` and `Quick.dat`.
//!
//! Each section is a site and the section's name is the site's. The
//! settings whose meaning is documented are read: `IP`, `port`, `user`,
//! `pass`. Every other setting is counted by name and reported, not
//! guessed at.

use std::collections::BTreeMap;

use lightfxp_config::SiteEntry;
use lightfxp_config::choices::{ConnectionType, LoginType};

use crate::ini::Section;
use crate::password;

/// A site as FlashFXP has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FoundSite {
    /// The name of the site.
    pub name: String,
    /// The groups it is in, outermost first.
    pub group: Vec<String>,
    /// Its address. Empty when the section has none.
    pub host: String,
    /// Its port, when it is a number.
    pub port: Option<u16>,
    /// The user name.
    pub user: String,
    /// The password, when there is one and it could be read.
    pub password: Option<String>,
}

impl FoundSite {
    /// The name with its groups, for messages.
    #[must_use]
    pub fn display_name(&self) -> String {
        let mut parts = self.group.clone();
        parts.push(self.name.clone());
        parts.join(" / ")
    }

    /// The site as LightFXP keeps one. The connection type is not among
    /// what is documented: port 22 is taken for SFTP and port 990 for
    /// implicit TLS; everything else starts as plain FTP, the one type
    /// every FTP server accepts, to be changed by its owner.
    #[must_use]
    pub fn to_entry(&self) -> SiteEntry {
        let connection = match self.port {
            Some(22) => ConnectionType::Sftp,
            Some(990) => ConnectionType::FtpImplicit,
            _ => ConnectionType::Ftp,
        };
        let anonymous = self.user.is_empty() || self.user.eq_ignore_ascii_case("anonymous");
        let mut entry = SiteEntry::named(&self.name);
        entry.group.clone_from(&self.group);
        entry.connection = connection;
        entry.addresses = if self.host.is_empty() {
            Vec::new()
        } else if self.host.contains(':') && !self.host.starts_with('[') {
            vec![format!("[{}]", self.host)]
        } else {
            vec![self.host.clone()]
        };
        entry.port = match self.port {
            Some(port) if port != connection.default_port() => port,
            _ => 0,
        };
        if anonymous {
            entry.login = LoginType::Anonymous;
        } else {
            entry.login = LoginType::Normal;
            entry.user.clone_from(&self.user);
        }
        entry
    }
}

/// What a sites file was found to hold.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SitesFile {
    /// The sites, in the order of the file.
    pub sites: Vec<FoundSite>,
    /// Settings seen and not understood, and how many sites have each.
    pub not_understood: BTreeMap<String, usize>,
    /// What went wrong with single sites.
    pub notes: Vec<String>,
}

/// Splits the name of a section into groups and site. FlashFXP writes a
/// site in a group with separator characters in the name: control
/// characters in its files, a backslash on its command line.
fn split_name(section: &str) -> (Vec<String>, String) {
    let mut parts: Vec<String> = section
        .split(|character: char| character.is_control() || character == '\\')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let name = parts.pop().unwrap_or_default();
    (parts, name)
}

/// Reads the sites out of the sections of a file.
#[must_use]
pub fn read(sections: &[Section]) -> SitesFile {
    let mut file = SitesFile::default();
    for section in sections {
        let (group, name) = split_name(&section.name);
        if name.is_empty() {
            continue;
        }
        let mut site = FoundSite {
            name,
            group,
            ..FoundSite::default()
        };
        for (key, value) in &section.settings {
            match key.to_ascii_lowercase().as_str() {
                "ip" => value.trim().clone_into(&mut site.host),
                "port" => site.port = value.trim().parse().ok(),
                "user" => value.trim().clone_into(&mut site.user),
                "pass" => match password::decode(value) {
                    Ok(password) => site.password = Some(password),
                    Err(error) => file.notes.push(format!("{}: {error}", site.display_name())),
                },
                _ => *file.not_understood.entry(key.clone()).or_insert(0) += 1,
            }
        }
        if site.host.is_empty() {
            // A section without an address is a group, or something else
            // that is not a site: nothing to connect to.
            continue;
        }
        file.sites.push(site);
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ini;

    fn file(text: &str) -> SitesFile {
        read(&ini::parse(text.as_bytes()))
    }

    #[test]
    fn the_documented_settings_are_read_and_the_rest_is_counted() {
        let pass = password::encode("s3cret", 0x42);
        let found = file(&format!(
            "[My site]\r\nIP=ftp.example.org\r\nport=2121\r\nuser=me\r\npass={pass}\r\n\
             created=40000\r\nSomething=1\r\n\
             [Other]\r\nIP=10.0.0.1\r\nuser=anonymous\r\nSomething=2\r\n"
        ));
        assert_eq!(
            found.sites,
            [
                FoundSite {
                    name: "My site".to_owned(),
                    group: Vec::new(),
                    host: "ftp.example.org".to_owned(),
                    port: Some(2121),
                    user: "me".to_owned(),
                    password: Some("s3cret".to_owned()),
                },
                FoundSite {
                    name: "Other".to_owned(),
                    host: "10.0.0.1".to_owned(),
                    user: "anonymous".to_owned(),
                    ..FoundSite::default()
                },
            ]
        );
        assert_eq!(
            found.not_understood,
            BTreeMap::from([("Something".to_owned(), 2), ("created".to_owned(), 1)])
        );
        assert!(found.notes.is_empty());
    }

    #[test]
    fn groups_come_from_the_separators_in_the_name() {
        let found = file(
            "[Work\u{3}Mirrors\u{3}Main]\nIP=a\n[Home\\Box]\nIP=b\n[Plain]\nIP=c\n\
             [\u{3}Lead]\nIP=d\n[Only a group\u{3}]\n[No address]\nuser=x\n",
        );
        let names: Vec<(Vec<String>, &str)> = found
            .sites
            .iter()
            .map(|site| (site.group.clone(), site.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                (vec!["Work".to_owned(), "Mirrors".to_owned()], "Main"),
                (vec!["Home".to_owned()], "Box"),
                (Vec::new(), "Plain"),
                (Vec::new(), "Lead"),
            ],
            "what has no address is not a site"
        );
        assert_eq!(found.sites[0].display_name(), "Work / Mirrors / Main");
    }

    #[test]
    fn a_password_that_cannot_be_read_does_not_cost_the_site() {
        let found = file("[Odd]\nIP=h\nuser=me\npass=not-hex\nport=lots\n");
        assert_eq!(found.sites.len(), 1);
        assert_eq!(found.sites[0].password, None);
        assert_eq!(found.sites[0].port, None);
        assert_eq!(found.notes.len(), 1);
        assert!(found.notes[0].starts_with("Odd: "), "{:?}", found.notes);
        assert!(
            !found.notes[0].contains("not-hex"),
            "the field is not repeated"
        );
    }

    #[test]
    fn a_found_site_becomes_a_site_of_the_site_manager() {
        let site = |port: Option<u16>, user: &str| FoundSite {
            name: "n".to_owned(),
            group: vec!["g".to_owned()],
            host: "h.example.org".to_owned(),
            port,
            user: user.to_owned(),
            password: None,
        };
        let plain = site(Some(21), "me").to_entry();
        assert_eq!(plain.connection, ConnectionType::Ftp);
        assert_eq!((plain.port, plain.login), (0, LoginType::Normal));
        assert_eq!(plain.user, "me");
        assert_eq!(plain.group, ["g"]);
        assert_eq!(plain.endpoints(), [("h.example.org".to_owned(), 21)]);

        let odd_port = site(Some(1337), "me").to_entry();
        assert_eq!(odd_port.endpoints(), [("h.example.org".to_owned(), 1337)]);
        assert_eq!(
            site(Some(22), "me").to_entry().connection,
            ConnectionType::Sftp
        );
        assert_eq!(
            site(Some(990), "me").to_entry().connection,
            ConnectionType::FtpImplicit
        );
        assert_eq!(site(None, "me").to_entry().endpoints()[0].1, 21);
        for anonymous in ["", "anonymous", "Anonymous"] {
            let entry = site(None, anonymous).to_entry();
            assert_eq!(entry.login, LoginType::Anonymous);
            assert!(entry.user.is_empty());
        }
        // An IPv6 address is written the way an address box takes it.
        let mut v6 = site(Some(21), "me");
        v6.host = "2001:db8::1".to_owned();
        assert_eq!(v6.to_entry().endpoints(), [("2001:db8::1".to_owned(), 21)]);
    }
}
