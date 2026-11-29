// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything needed to connect to a site, worked out from its settings.
//!
//! The Site Manager stores a site as an entry plus overrides; the
//! preferences hold the global values. A [`ConnectionSpec`] is the result of
//! folding the two: where to connect, how to log in, which certificates to
//! accept, and the options of the FTP session.

use std::fmt;
use std::net::IpAddr;
use std::time::Duration;

use lightfxp_config::choices::{
    BufferSize, CharacterEncoding, ConnectionType, DataMode, ListCommand, LoginType,
    PassiveAddress, Pret, TimeZone, TlsFloor,
};
use lightfxp_config::settings::Connection;
use lightfxp_config::{Scheme, Settings, Site, SiteEntry, SiteOptions};
use lightfxp_ftp::{
    AuthMechanism, DataMode as SessionDataMode, ListMethod, PassiveAddress as SessionPassive,
    Pret as SessionPret, SessionOptions, UploadResume,
};
use lightfxp_net::{Fingerprint, TlsVersion, TrustPolicy};

/// How a control connection is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// Not at all.
    None,
    /// TLS asked for with `AUTH`.
    Explicit(AuthMechanism),
    /// TLS from the first byte.
    Implicit,
}

/// Why a site cannot be connected to as configured.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SpecError {
    /// The site has no address that can be read.
    #[error("the site has no usable address")]
    NoAddress,
    /// The user name is blank and has to be asked.
    #[error("the site has no user name")]
    NoUser,
    /// The password has to be asked: the login type says so, or none is stored.
    #[error("the site needs a password")]
    NoPassword,
    /// SFTP sites are not handled by this build yet.
    #[error("SFTP is not available in this version")]
    Sftp,
    /// The site asks for TLS below 1.2, TLS compression or a cipher list,
    /// which only the legacy backend provides.
    #[error("this site needs the legacy TLS backend, which is not available in this version")]
    LegacyTls,
}

/// Everything needed to connect to a site.
#[derive(Clone)]
pub struct ConnectionSpec {
    /// The stored site this comes from, if any.
    pub site_id: Option<String>,
    /// What to call the connection on screen.
    pub name: String,
    /// Host and port of each address to try, in order.
    pub endpoints: Vec<(String, u16)>,
    /// How the control connection is protected.
    pub protection: Protection,
    /// The user name sent with `USER`.
    pub user: String,
    /// The password sent with `PASS`.
    pub password: String,
    /// Sent with `ACCT` if the server asks. Empty for none.
    pub account: String,
    /// The directory entered after login. Empty for wherever the server puts us.
    pub remote_path: Vec<u8>,
    /// Commands sent after login, as typed.
    pub login_commands: Vec<String>,
    /// Which certificates are accepted.
    pub trust: TrustPolicy,
    /// How many more times to go through the addresses after a failure.
    pub retries: u32,
    /// The pause before going through the addresses again.
    pub retry_delay: Duration,
    /// The options of the FTP session.
    pub session: SessionOptions,
    /// How far east of UTC the site's clock is, in minutes: what turns the
    /// dates of its listings into moments in time.
    pub zone_minutes: i32,
    /// The site's options in full, for what the session does not decide:
    /// transfer rules, limits, site-to-site behaviour.
    pub options: SiteOptions,
}

// The password must not end up in a log or an error message.
impl fmt::Debug for ConnectionSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectionSpec")
            .field("name", &self.name)
            .field("endpoints", &self.endpoints)
            .field("protection", &self.protection)
            .field("user", &self.user)
            .field("password", &"****")
            .finish_non_exhaustive()
    }
}

/// Credentials supplied at connect time, when the site does not store them.
#[derive(Clone, Default)]
pub struct Credentials {
    /// Replaces a blank user name.
    pub user: Option<String>,
    /// The password: from the vault, or typed.
    pub password: Option<String>,
}

impl ConnectionSpec {
    /// The connection for an address typed in the quick-connect box or on
    /// the command line, using the global options.
    #[must_use]
    pub fn from_address(site: &Site, settings: &Settings, approved: &[Fingerprint]) -> Self {
        let (entry, password) = SiteEntry::from_address(site);
        let mut spec = Self::assemble(&entry, settings.site.clone(), settings, approved);
        spec.site_id = None;
        spec.name.clone_from(&site.host);
        spec.user.clone_from(&site.user);
        // An address without a password logs in with an empty one.
        spec.password = password.unwrap_or_default();
        spec
    }

    /// The connection for a stored site. `options` are the site's options
    /// already resolved through its groups; `approved` are certificates
    /// accepted during this run, in addition to those stored with the site.
    pub fn from_site(
        entry: &SiteEntry,
        options: SiteOptions,
        settings: &Settings,
        credentials: Credentials,
        approved: &[Fingerprint],
    ) -> Result<Self, SpecError> {
        if entry.connection == ConnectionType::Sftp {
            return Err(SpecError::Sftp);
        }
        if entry.connection.is_encrypted() && options.needs_legacy_tls() {
            return Err(SpecError::LegacyTls);
        }
        let mut spec = Self::assemble(entry, options, settings, approved);
        if spec.endpoints.is_empty() {
            return Err(SpecError::NoAddress);
        }

        match entry.login {
            LoginType::Anonymous => {
                "anonymous".clone_into(&mut spec.user);
                spec.password.clone_from(&settings.general.anonymous_email);
            }
            LoginType::Normal | LoginType::Prompt | LoginType::Key | LoginType::Agent => {
                spec.user = match (entry.user.is_empty(), credentials.user) {
                    (false, _) => entry.user.clone(),
                    (true, Some(user)) if !user.is_empty() => user,
                    (true, _) => return Err(SpecError::NoUser),
                };
                spec.password = credentials.password.ok_or(SpecError::NoPassword)?;
            }
        }
        Ok(spec)
    }

    /// The parts that do not depend on credentials.
    fn assemble(
        entry: &SiteEntry,
        options: SiteOptions,
        settings: &Settings,
        approved: &[Fingerprint],
    ) -> Self {
        let protection = match entry.connection {
            ConnectionType::Ftp | ConnectionType::Sftp => Protection::None,
            ConnectionType::FtpExplicitTls => Protection::Explicit(AuthMechanism::Tls),
            ConnectionType::FtpExplicitSsl => Protection::Explicit(AuthMechanism::Ssl),
            ConnectionType::FtpImplicit => Protection::Implicit,
        };
        let endpoints = entry.endpoints();
        let port = endpoints.first().map_or(0, |(_, port)| *port);

        let mut pinned: Vec<Fingerprint> = entry
            .trusted_certificates
            .iter()
            .filter_map(|text| Fingerprint::from_hex(text))
            .collect();
        pinned.extend_from_slice(approved);
        let trust = TrustPolicy {
            pinned,
            data_certificate_must_match: options.check_data_certificate,
            min_version: match options.tls_minimum_version {
                TlsFloor::Tls13 => TlsVersion::Tls13,
                TlsFloor::Tls10 | TlsFloor::Tls11 | TlsFloor::Tls12 => TlsVersion::Tls12,
            },
            ..TrustPolicy::default()
        };

        Self {
            site_id: Some(entry.id.clone()),
            name: entry.name.clone(),
            protection,
            user: String::new(),
            password: String::new(),
            account: entry.account.clone(),
            remote_path: entry.remote_path.clone().into_bytes(),
            login_commands: entry.login_commands.clone(),
            trust,
            retries: options.retry_count,
            retry_delay: Duration::from_secs(u64::from(options.retry_delay_seconds)),
            session: SessionOptions {
                // FlashFXP "Restart transfer if no data is transferred for N
                // seconds": a transfer that stalls that long fails, and the
                // queue tries it again.
                data_idle_timeout: match settings.transfer.stalled_seconds {
                    0 => SessionOptions::default().data_idle_timeout,
                    seconds => Duration::from_secs(u64::from(seconds)),
                },
                ..session_options(
                    &options,
                    &settings.connection,
                    port,
                    protection != Protection::None,
                )
            },
            zone_minutes: match entry.time_zone {
                TimeZone::Auto => 0,
                TimeZone::OffsetMinutes(minutes) => i32::from(minutes),
            },
            endpoints,
            options,
        }
    }
}

/// The options of the FTP session for a site.
///
/// `port` and `encrypted` describe the control connection: FlashFXP's "Use
/// this IP only for non-port 21 and SSL/TLS connections" depends on them,
/// because a router rewrites the address in `PORT` only when it can read the
/// control connection and recognises it as FTP.
#[must_use]
pub fn session_options(
    options: &SiteOptions,
    connection: &Connection,
    port: u16,
    encrypted: bool,
) -> SessionOptions {
    let router_can_fix_it = port == 21 && !encrypted;
    let announce_address = options.use_active_address
        && !(connection.active_address_only_when_needed && router_can_fix_it);
    let buffer = |size: BufferSize| match size {
        BufferSize::Default | BufferSize::Auto => None,
        BufferSize::Kilobytes(kilobytes) => Some(kilobytes.clamp(4, 1024) * 1024),
    };
    let ports = (
        connection.active_port_minimum.max(1),
        connection.active_port_maximum,
    );

    SessionOptions {
        connect_timeout: Duration::from_secs(u64::from(options.connect_timeout_seconds.max(1))),
        data_mode: match options.data_mode {
            DataMode::Passive => SessionDataMode::Passive,
            DataMode::Active => SessionDataMode::Active,
        },
        active_address: announce_address
            .then(|| connection.active_address.trim().parse::<IpAddr>().ok())
            .flatten(),
        active_ports: (connection.limit_active_ports && ports.0 <= ports.1)
            .then_some(ports.0..=ports.1),
        upload_resume: if options.resume_uploads_with_appe {
            UploadResume::Append
        } else {
            UploadResume::Restart
        },
        passive_address: match options.passive_address {
            PassiveAddress::Auto => SessionPassive::Auto,
            PassiveAddress::SiteAddress => SessionPassive::ControlHost,
            PassiveAddress::Announced => SessionPassive::AsSent,
        },
        pret: match options.pret {
            Pret::Auto => SessionPret::Auto,
            Pret::Always => SessionPret::Always,
            Pret::Never => SessionPret::Never,
        },
        list_method: match options.list_command {
            ListCommand::Auto => ListMethod::Auto,
            ListCommand::List => ListMethod::List,
            ListCommand::Mlsd => ListMethod::Mlsd,
            ListCommand::StatL => ListMethod::StatL,
        },
        list_flags: options.list_parameters.flags().to_owned(),
        use_feat: options.use_feat,
        request_utf8: options.character_encoding != CharacterEncoding::Ansi,
        protect_listings: options.secure_listing,
        protect_transfers: options.secure_transfers,
        bind_address: options.bind_address.trim().parse().ok(),
        send_buffer: buffer(options.send_buffer),
        receive_buffer: buffer(options.receive_buffer),
        ..SessionOptions::default()
    }
}

/// The scheme of an address for a connection type, when it has one.
#[must_use]
pub const fn scheme_of(connection: ConnectionType) -> Option<Scheme> {
    match connection {
        ConnectionType::Ftp => Some(Scheme::Plain),
        ConnectionType::FtpExplicitTls | ConnectionType::FtpExplicitSsl => {
            Some(Scheme::ExplicitTls)
        }
        ConnectionType::FtpImplicit => Some(Scheme::ImplicitTls),
        ConnectionType::Sftp => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightfxp_config::choices::ListParameters;
    use lightfxp_ftp::ExtendedPassive;

    fn entry() -> SiteEntry {
        SiteEntry {
            addresses: vec![
                "bnc1.example.org".to_owned(),
                "bnc2.example.org:2222".to_owned(),
            ],
            port: 1337,
            user: "me".to_owned(),
            ..SiteEntry::named("site")
        }
    }

    fn password(text: &str) -> Credentials {
        Credentials {
            user: None,
            password: Some(text.to_owned()),
        }
    }

    fn spec(entry: &SiteEntry, options: SiteOptions) -> Result<ConnectionSpec, SpecError> {
        ConnectionSpec::from_site(entry, options, &Settings::new(), password("secret"), &[])
    }

    #[test]
    fn a_site_becomes_a_connection() {
        let mut entry = entry();
        entry.account = "acct".to_owned();
        entry.remote_path = "/incoming".to_owned();
        entry.login_commands = vec!["SITE IDLE 7200".to_owned()];
        let spec = spec(&entry, SiteOptions::default()).unwrap();
        assert_eq!(spec.site_id.as_deref(), Some(entry.id.as_str()));
        assert_eq!(spec.name, "site");
        assert_eq!(
            spec.endpoints,
            [
                ("bnc1.example.org".to_owned(), 1337),
                ("bnc2.example.org".to_owned(), 2222)
            ]
        );
        assert_eq!(spec.protection, Protection::Explicit(AuthMechanism::Tls));
        assert_eq!(
            (spec.user.as_str(), spec.password.as_str()),
            ("me", "secret")
        );
        assert_eq!(spec.account, "acct");
        assert_eq!(spec.remote_path, b"/incoming");
        assert_eq!(spec.login_commands, ["SITE IDLE 7200"]);
        assert_eq!(spec.retries, 5);
        assert_eq!(spec.retry_delay, Duration::from_secs(10));
    }

    #[test]
    fn every_connection_type() {
        let mut entry = entry();
        for (connection, expected) in [
            (ConnectionType::Ftp, Ok(Protection::None)),
            (
                ConnectionType::FtpExplicitTls,
                Ok(Protection::Explicit(AuthMechanism::Tls)),
            ),
            (
                ConnectionType::FtpExplicitSsl,
                Ok(Protection::Explicit(AuthMechanism::Ssl)),
            ),
            (ConnectionType::FtpImplicit, Ok(Protection::Implicit)),
            (ConnectionType::Sftp, Err(SpecError::Sftp)),
        ] {
            entry.connection = connection;
            let got = spec(&entry, SiteOptions::default()).map(|spec| spec.protection);
            assert_eq!(got, expected, "{connection:?}");
        }
        assert_eq!(
            ConnectionType::ALL.len(),
            5,
            "a new connection type needs a case here"
        );
    }

    #[test]
    fn every_login_type() {
        let mut settings = Settings::new();
        settings.general.anonymous_email = "guest@example.org".to_owned();
        let none = Credentials::default();
        let build = |entry: &SiteEntry, credentials: Credentials| {
            ConnectionSpec::from_site(entry, SiteOptions::default(), &settings, credentials, &[])
                .map(|spec| (spec.user, spec.password))
        };
        let pair = |user: &str, password: &str| Ok((user.to_owned(), password.to_owned()));

        let mut entry = entry();
        entry.login = LoginType::Anonymous;
        assert_eq!(
            build(&entry, none.clone()),
            pair("anonymous", "guest@example.org")
        );
        assert_eq!(
            build(&entry, password("ignored")),
            pair("anonymous", "guest@example.org"),
            "an anonymous login never sends a stored password"
        );

        for login in [
            LoginType::Normal,
            LoginType::Prompt,
            LoginType::Key,
            LoginType::Agent,
        ] {
            entry.login = login;
            assert_eq!(build(&entry, password("pw")), pair("me", "pw"), "{login:?}");
            assert_eq!(
                build(&entry, none.clone()),
                Err(SpecError::NoPassword),
                "{login:?}"
            );
        }
        assert_eq!(
            LoginType::ALL.len(),
            5,
            "a new login type needs a case here"
        );

        // A blank user name is asked for; the stored one wins over a typed one.
        entry.login = LoginType::Normal;
        entry.user.clear();
        assert_eq!(build(&entry, password("pw")), Err(SpecError::NoUser));
        let typed = Credentials {
            user: Some("typed".to_owned()),
            password: Some("pw".to_owned()),
        };
        assert_eq!(build(&entry, typed.clone()), pair("typed", "pw"));
        entry.user = "stored".to_owned();
        assert_eq!(build(&entry, typed), pair("stored", "pw"));
    }

    #[test]
    fn a_site_without_a_readable_address_is_refused() {
        let mut entry = entry();
        entry.addresses.clear();
        assert_eq!(
            spec(&entry, SiteOptions::default()).unwrap_err(),
            SpecError::NoAddress
        );
        entry.addresses = vec![":21".to_owned()];
        assert_eq!(
            spec(&entry, SiteOptions::default()).unwrap_err(),
            SpecError::NoAddress
        );
    }

    #[test]
    fn options_only_the_legacy_backend_has_are_refused_not_ignored() {
        let entry = entry();
        for options in [
            SiteOptions {
                tls_minimum_version: TlsFloor::Tls10,
                ..SiteOptions::default()
            },
            SiteOptions {
                tls_minimum_version: TlsFloor::Tls11,
                ..SiteOptions::default()
            },
            SiteOptions {
                tls_compression: true,
                ..SiteOptions::default()
            },
            SiteOptions {
                tls_ciphers: "AES256-SHA".to_owned(),
                ..SiteOptions::default()
            },
        ] {
            assert_eq!(
                spec(&entry, options.clone()).unwrap_err(),
                SpecError::LegacyTls
            );
            // Without encryption those options mean nothing and block nothing.
            let mut plain = entry.clone();
            plain.connection = ConnectionType::Ftp;
            assert!(spec(&plain, options).is_ok());
        }
    }

    #[test]
    fn certificates_and_tls_versions() {
        let stored = Fingerprint::of(b"stored");
        let approved = Fingerprint::of(b"approved just now");
        let mut entry = entry();
        entry.trusted_certificates = vec![stored.to_string(), "not a fingerprint".to_owned()];

        let build = |options: SiteOptions| {
            let credentials = password("pw");
            ConnectionSpec::from_site(&entry, options, &Settings::new(), credentials, &[approved])
                .unwrap()
                .trust
        };
        let trust = build(SiteOptions::default());
        assert_eq!(
            trust.pinned,
            [stored, approved],
            "unreadable entries are left out"
        );
        assert!(trust.system_roots);
        assert!(trust.data_certificate_must_match);
        assert_eq!(
            (trust.min_version, trust.max_version),
            (TlsVersion::Tls12, TlsVersion::Tls13)
        );

        let trust = build(SiteOptions {
            tls_minimum_version: TlsFloor::Tls13,
            check_data_certificate: false,
            ..SiteOptions::default()
        });
        assert_eq!(trust.min_version, TlsVersion::Tls13);
        assert!(!trust.data_certificate_must_match);
    }

    #[test]
    fn a_typed_address_uses_the_global_options() {
        let mut settings = Settings::new();
        settings.site.list_command = ListCommand::StatL;
        settings.site.retry_count = 0;
        let approved = [Fingerprint::of(b"x")];

        let site = Site::parse("ftps://u:p@host.example.org/pub").unwrap();
        let spec = ConnectionSpec::from_address(&site, &settings, &approved);
        assert_eq!(spec.site_id, None);
        assert_eq!(spec.name, "host.example.org");
        assert_eq!(spec.endpoints, [("host.example.org".to_owned(), 990)]);
        assert_eq!(spec.protection, Protection::Implicit);
        assert_eq!((spec.user.as_str(), spec.password.as_str()), ("u", "p"));
        assert_eq!(spec.remote_path, b"/pub");
        assert_eq!(spec.session.list_method, ListMethod::StatL);
        assert_eq!(spec.retries, 0);
        assert_eq!(spec.trust.pinned, approved);

        let site = Site::parse("ftp://host").unwrap();
        let spec = ConnectionSpec::from_address(&site, &settings, &[]);
        assert_eq!(
            (spec.user.as_str(), spec.password.as_str()),
            ("anonymous", "")
        );
        assert_eq!(spec.protection, Protection::None);
    }

    #[test]
    fn the_password_is_not_printed() {
        let spec = spec(&entry(), SiteOptions::default()).unwrap();
        assert!(!format!("{spec:?}").contains("secret"));
    }

    // ---- Session options, one FlashFXP option at a time ---------------------

    fn session(options: &SiteOptions) -> SessionOptions {
        session_options(options, &Connection::default(), 1337, true)
    }

    #[test]
    fn defaults_map_to_the_session_defaults() {
        let got = session(&SiteOptions::default());
        let expected = SessionOptions::default();
        assert_eq!(got.connect_timeout, expected.connect_timeout);
        assert_eq!(got.data_mode, expected.data_mode);
        assert_eq!(got.active_address, None);
        assert_eq!(got.active_ports, None);
        assert_eq!(got.upload_resume, expected.upload_resume);
        assert_eq!(got.passive_address, expected.passive_address);
        assert_eq!(got.extended_passive, ExtendedPassive::Auto);
        assert_eq!(got.pret, expected.pret);
        assert_eq!(got.list_method, expected.list_method);
        assert_eq!(got.list_flags, expected.list_flags);
        assert_eq!(got.use_feat, expected.use_feat);
        assert_eq!(got.request_utf8, expected.request_utf8);
        assert_eq!(got.protect_listings, expected.protect_listings);
        assert_eq!(got.protect_transfers, expected.protect_transfers);
        assert_eq!(
            (got.bind_address, got.send_buffer, got.receive_buffer),
            (None, None, None)
        );
    }

    #[test]
    fn list_command_and_parameters() {
        for (command, method) in [
            (ListCommand::Auto, ListMethod::Auto),
            (ListCommand::List, ListMethod::List),
            (ListCommand::Mlsd, ListMethod::Mlsd),
            (ListCommand::StatL, ListMethod::StatL),
        ] {
            let options = SiteOptions {
                list_command: command,
                ..SiteOptions::default()
            };
            assert_eq!(session(&options).list_method, method);
        }
        assert_eq!(ListCommand::ALL.len(), 4);
        for (parameters, flags) in [
            (ListParameters::Default, ""),
            (ListParameters::ShowHidden, "-al"),
            (ListParameters::Custom("-laT".to_owned()), "-laT"),
        ] {
            let options = SiteOptions {
                list_parameters: parameters,
                ..SiteOptions::default()
            };
            assert_eq!(session(&options).list_flags, flags);
        }
    }

    #[test]
    fn data_connection_mode_passive_address_and_pret() {
        let active = SiteOptions {
            data_mode: DataMode::Active,
            ..SiteOptions::default()
        };
        assert_eq!(session(&active).data_mode, SessionDataMode::Active);
        assert_eq!(
            session(&SiteOptions::default()).data_mode,
            SessionDataMode::Passive
        );

        for (choice, expected) in [
            (PassiveAddress::Auto, SessionPassive::Auto),
            (PassiveAddress::SiteAddress, SessionPassive::ControlHost),
            (PassiveAddress::Announced, SessionPassive::AsSent),
        ] {
            let options = SiteOptions {
                passive_address: choice,
                ..SiteOptions::default()
            };
            assert_eq!(session(&options).passive_address, expected);
        }
        assert_eq!(PassiveAddress::ALL.len(), 3);

        for (choice, expected) in [
            (Pret::Auto, SessionPret::Auto),
            (Pret::Always, SessionPret::Always),
            (Pret::Never, SessionPret::Never),
        ] {
            let options = SiteOptions {
                pret: choice,
                ..SiteOptions::default()
            };
            assert_eq!(session(&options).pret, expected);
        }
        assert_eq!(Pret::ALL.len(), 3);
    }

    #[test]
    fn the_forced_active_address_in_every_combination() {
        // (site asks for it, only when needed, port, encrypted) -> announced?
        let address: IpAddr = "203.0.113.9".parse().unwrap();
        for use_it in [false, true] {
            for only_when_needed in [false, true] {
                for port in [21, 2121] {
                    for encrypted in [false, true] {
                        let options = SiteOptions {
                            use_active_address: use_it,
                            ..SiteOptions::default()
                        };
                        let connection = Connection {
                            active_address: " 203.0.113.9 ".to_owned(),
                            active_address_only_when_needed: only_when_needed,
                            ..Connection::default()
                        };
                        let got = session_options(&options, &connection, port, encrypted);
                        // A router can only correct PORT on a clear connection to port 21.
                        let router_fixes_it = port == 21 && !encrypted;
                        let expected = use_it && !(only_when_needed && router_fixes_it);
                        assert_eq!(
                            got.active_address,
                            expected.then_some(address),
                            "use={use_it} only_when_needed={only_when_needed} port={port} encrypted={encrypted}"
                        );
                    }
                }
            }
        }
        // An address that cannot be read is not announced.
        let options = SiteOptions {
            use_active_address: true,
            ..SiteOptions::default()
        };
        let connection = Connection {
            active_address: "not an address".to_owned(),
            ..Connection::default()
        };
        assert_eq!(
            session_options(&options, &connection, 1337, true).active_address,
            None
        );
    }

    #[test]
    fn the_active_port_range() {
        let options = SiteOptions::default();
        let range = |limit, minimum, maximum| {
            let connection = Connection {
                limit_active_ports: limit,
                active_port_minimum: minimum,
                active_port_maximum: maximum,
                ..Connection::default()
            };
            session_options(&options, &connection, 21, false).active_ports
        };
        assert_eq!(range(false, 5000, 5100), None);
        assert_eq!(range(true, 5000, 5100), Some(5000..=5100));
        assert_eq!(range(true, 5000, 5000), Some(5000..=5000));
        assert_eq!(range(true, 0, 10), Some(1..=10), "port 0 is not a port");
        assert_eq!(
            range(true, 6000, 5000),
            None,
            "an inverted range is ignored"
        );
    }

    #[test]
    fn resume_feat_encoding_and_protection() {
        let appe = SiteOptions {
            resume_uploads_with_appe: true,
            ..SiteOptions::default()
        };
        assert_eq!(session(&appe).upload_resume, UploadResume::Append);
        assert_eq!(
            session(&SiteOptions::default()).upload_resume,
            UploadResume::Restart
        );

        let no_feat = SiteOptions {
            use_feat: false,
            ..SiteOptions::default()
        };
        assert!(!session(&no_feat).use_feat);

        for (encoding, utf8) in [
            (CharacterEncoding::Auto, true),
            (CharacterEncoding::Utf8, true),
            (CharacterEncoding::Ansi, false),
        ] {
            let options = SiteOptions {
                character_encoding: encoding,
                ..SiteOptions::default()
            };
            assert_eq!(session(&options).request_utf8, utf8, "{encoding:?}");
        }

        for listing in [false, true] {
            for transfers in [false, true] {
                let options = SiteOptions {
                    secure_listing: listing,
                    secure_transfers: transfers,
                    ..SiteOptions::default()
                };
                let got = session(&options);
                assert_eq!(
                    (got.protect_listings, got.protect_transfers),
                    (listing, transfers)
                );
            }
        }
    }

    #[test]
    fn timeout_bind_address_and_buffers() {
        let options = SiteOptions {
            connect_timeout_seconds: 7,
            bind_address: " 192.0.2.4 ".to_owned(),
            send_buffer: BufferSize::Kilobytes(256),
            receive_buffer: BufferSize::Kilobytes(64),
            ..SiteOptions::default()
        };
        let got = session(&options);
        assert_eq!(got.connect_timeout, Duration::from_secs(7));
        assert_eq!(got.bind_address, Some("192.0.2.4".parse().unwrap()));
        assert_eq!(got.send_buffer, Some(256 * 1024));
        assert_eq!(got.receive_buffer, Some(64 * 1024));

        let options = SiteOptions {
            connect_timeout_seconds: 0,
            bind_address: "nonsense".to_owned(),
            send_buffer: BufferSize::Auto,
            receive_buffer: BufferSize::Kilobytes(1_000_000),
            ..SiteOptions::default()
        };
        let got = session(&options);
        assert_eq!(
            got.connect_timeout,
            Duration::from_secs(1),
            "zero would never connect"
        );
        assert_eq!(got.bind_address, None);
        assert_eq!(got.send_buffer, None, "auto leaves it to the system");
        assert_eq!(
            got.receive_buffer,
            Some(1024 * 1024),
            "capped at FlashFXP's largest"
        );
    }

    #[test]
    fn schemes() {
        assert_eq!(scheme_of(ConnectionType::Ftp), Some(Scheme::Plain));
        assert_eq!(
            scheme_of(ConnectionType::FtpExplicitTls),
            Some(Scheme::ExplicitTls)
        );
        assert_eq!(
            scheme_of(ConnectionType::FtpExplicitSsl),
            Some(Scheme::ExplicitTls)
        );
        assert_eq!(
            scheme_of(ConnectionType::FtpImplicit),
            Some(Scheme::ImplicitTls)
        );
        assert_eq!(scheme_of(ConnectionType::Sftp), None);
    }

    #[test]
    fn time_zone_and_stalled_transfers() {
        let mut entry = entry();
        assert_eq!(
            spec(&entry, SiteOptions::default()).unwrap().zone_minutes,
            0
        );
        entry.time_zone = TimeZone::OffsetMinutes(-330);
        assert_eq!(
            spec(&entry, SiteOptions::default()).unwrap().zone_minutes,
            -330
        );

        let build = |stalled_seconds| {
            let mut settings = Settings::new();
            settings.transfer.stalled_seconds = stalled_seconds;
            let credentials = password("pw");
            ConnectionSpec::from_site(&entry, SiteOptions::default(), &settings, credentials, &[])
                .unwrap()
                .session
                .data_idle_timeout
        };
        assert_eq!(build(15), Duration::from_secs(15));
        assert_eq!(build(60), Duration::from_secs(60));
        assert_eq!(
            build(0),
            SessionOptions::default().data_idle_timeout,
            "off: the session's own patience"
        );
    }
}
