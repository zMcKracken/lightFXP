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
    PassiveAddress, Pret, ProxyChoice, TimeZone, TlsFloor,
};
use lightfxp_config::settings::Connection;
use lightfxp_config::{Scheme, Settings, Site, SiteEntry, SiteOptions};
use lightfxp_ftp::{
    AuthMechanism, DataMode as SessionDataMode, FtpProxy, FtpProxyKind, ListMethod,
    PassiveAddress as SessionPassive, Pret as SessionPret, SessionOptions, UploadResume,
};
use lightfxp_net::{Fingerprint, TlsVersion, TrustPolicy, Tunnel, TunnelKind};
use lightfxp_sftp::{Login, SftpOptions};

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

/// What a site too old for the default TLS backend is spoken to with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyTls {
    /// FlashFXP "Protocol version": the oldest version offered.
    pub oldest: TlsFloor,
    /// FlashFXP "Ciphers": an OpenSSL cipher string. Empty for all there are.
    pub ciphers: String,
}

impl LegacyTls {
    /// Everything the legacy backend has: TLS 1.0 and later, every cipher.
    /// What a site is given when nothing more is known about it than that
    /// the default backend cannot reach it. The newest version the server
    /// has is still the one that gets used.
    #[must_use]
    pub const fn widest() -> Self {
        Self {
            oldest: TlsFloor::Tls10,
            ciphers: String::new(),
        }
    }
}

/// Whether this build can reach sites that need the legacy TLS backend.
pub const LEGACY_TLS_AVAILABLE: bool = cfg!(feature = "legacy-tls");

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
    /// The site logs in with a private key, and the key was not given.
    #[error("the private key `{0}` of the site is not available")]
    NoKey(String),
    /// The proxy chosen speaks FTP: it cannot carry SFTP.
    #[error("the proxy `{0}` is an FTP proxy and cannot carry an SFTP connection")]
    FtpProxyForSftp(String),
    /// The site asks for TLS below 1.2, TLS compression or a cipher list,
    /// which only the legacy backend provides.
    #[error("this site needs the legacy TLS backend, which this build was made without")]
    LegacyTls,
    /// The site, or the preferences, name a proxy profile that does not exist.
    #[error("there is no proxy profile called `{0}`")]
    NoSuchProxy(String),
    /// The proxy profile says to ask for its password, and none was given.
    #[error("the proxy `{0}` needs a password")]
    NoProxyPassword(String),
}

/// What an SFTP site needs beyond what every site does.
#[derive(Debug, Clone)]
pub struct SftpSpec {
    /// How to prove who we are.
    pub login: Login,
    /// The host keys accepted for the site, as `algorithm fingerprint`.
    pub host_keys: Vec<String>,
    /// The options of the SSH connection. The proxy, the local address and
    /// the buffer sizes are those of [`ConnectionSpec::session`].
    pub options: SftpOptions,
    /// FlashFXP "SFTP: Disable for local network transfers": no
    /// compression when the site turns out to be on the local network.
    pub no_compression_on_local_network: bool,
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
    /// The options of the FTP session. A proxy that carries any connection
    /// (SOCKS, HTTP) is among them.
    pub session: SessionOptions,
    /// An FTP proxy to connect to instead, and tell where to go.
    pub ftp_proxy: Option<FtpProxy>,
    /// Set for a site that needs the legacy TLS backend: how old it may go.
    pub legacy: Option<LegacyTls>,
    /// Set for an SFTP site.
    pub sftp: Option<SftpSpec>,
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
    /// The password of the proxy the site goes through: from the vault, or typed.
    pub proxy_password: Option<String>,
    /// The site's private key, as the text of an OpenSSH key file.
    pub private_key: Option<String>,
    /// What unlocks the private key, if it is locked.
    pub key_passphrase: Option<String>,
}

impl ConnectionSpec {
    /// Marks an encrypted FTP connection for the legacy TLS backend, unless
    /// it is marked already. Returns whether the connection is now one for
    /// that backend: not for a clear connection or an SFTP one, and not in
    /// a build made without it.
    pub fn allow_legacy_tls(&mut self) -> bool {
        if !LEGACY_TLS_AVAILABLE || self.sftp.is_some() || self.protection == Protection::None {
            return false;
        }
        if self.legacy.is_none() {
            self.legacy = Some(LegacyTls::widest());
        }
        true
    }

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
        if let Some(sftp) = &mut spec.sftp {
            sftp.login = Login::Password(spec.password.clone());
        }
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
        let legacy =
            (entry.connection.is_encrypted() && options.needs_legacy_tls()).then(|| LegacyTls {
                oldest: options.tls_minimum_version,
                ciphers: options.tls_ciphers.clone(),
            });
        if legacy.is_some() && !LEGACY_TLS_AVAILABLE {
            return Err(SpecError::LegacyTls);
        }
        let mut spec = Self::assemble(entry, options, settings, approved);
        spec.legacy = legacy;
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
                // Over SSH a key or the agent is enough: a password, when
                // there is one, is only what to fall back on.
                let key_based = matches!(entry.login, LoginType::Key | LoginType::Agent);
                spec.password = match credentials.password {
                    Some(password) => password,
                    None if spec.sftp.is_some() && key_based => String::new(),
                    None => return Err(SpecError::NoPassword),
                };
            }
        }
        if let Some(sftp) = &mut spec.sftp {
            sftp.login = match entry.login {
                LoginType::Key => Login::Key {
                    key: credentials
                        .private_key
                        .ok_or_else(|| SpecError::NoKey(entry.private_key.clone()))?,
                    passphrase: credentials.key_passphrase,
                    password: (!spec.password.is_empty()).then(|| spec.password.clone()),
                },
                LoginType::Agent => Login::Agent { socket: None },
                LoginType::Anonymous | LoginType::Normal | LoginType::Prompt => {
                    Login::Password(spec.password.clone())
                }
            };
        }
        spec.through(
            settings,
            &entry.proxy,
            credentials.proxy_password.as_deref(),
        )
    }

    /// The name of the proxy profile a site's choice comes down to, if any.
    #[must_use]
    pub fn proxy_profile<'a>(settings: &'a Settings, choice: &'a ProxyChoice) -> Option<&'a str> {
        let name = match choice {
            ProxyChoice::None => return None,
            ProxyChoice::Global => settings.proxies.default_profile.as_str(),
            ProxyChoice::Named(name) => name.as_str(),
        };
        (!name.is_empty()).then_some(name)
    }

    /// Routes the connection through the proxy a site's choice comes down
    /// to: the one it names, the default one, or none.
    pub fn through(
        mut self,
        settings: &Settings,
        choice: &ProxyChoice,
        password: Option<&str>,
    ) -> Result<Self, SpecError> {
        self.session.proxy = None;
        self.ftp_proxy = None;
        let Some(name) = Self::proxy_profile(settings, choice) else {
            return Ok(self);
        };
        let profile = settings
            .proxies
            .profiles
            .iter()
            .find(|profile| profile.name == name)
            .ok_or_else(|| SpecError::NoSuchProxy(name.to_owned()))?;
        if profile.prompt_for_password && password.is_none() {
            return Err(SpecError::NoProxyPassword(name.to_owned()));
        }
        let password = password.unwrap_or_default().to_owned();
        let tunnel = |kind| Tunnel {
            kind,
            host: profile.host.clone(),
            port: profile.port,
            user: profile.user.clone(),
            password: password.clone(),
        };
        // FlashFXP's numbering: 0 none, 1 to 4 carry any connection, 5 to 15 speak FTP.
        match profile.kind {
            0 => {}
            1 => self.session.proxy = Some(tunnel(TunnelKind::Socks4)),
            2 => self.session.proxy = Some(tunnel(TunnelKind::Socks4a)),
            3 => self.session.proxy = Some(tunnel(TunnelKind::Socks5)),
            4 => self.session.proxy = Some(tunnel(TunnelKind::Http)),
            _ if self.sftp.is_some() => {
                return Err(SpecError::FtpProxyForSftp(name.to_owned()));
            }
            number => {
                let kind = FtpProxyKind::from_number(number)
                    .ok_or_else(|| SpecError::NoSuchProxy(format!("{name} (type {number})")))?;
                self.ftp_proxy = Some(FtpProxy {
                    kind,
                    host: profile.host.clone(),
                    port: profile.port,
                    user: profile.user.clone(),
                    password,
                });
            }
        }
        Ok(self)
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
                // FlashFXP "Compression (MODE Z)", per kind of transfer.
                compress_listings: options.mode_z_list,
                compress_uploads: options.mode_z_upload,
                compress_downloads: options.mode_z_download,
                compression_level: settings.transfer.mode_z_level,
                compress_on_local_network: !settings.transfer.no_mode_z_on_local_network,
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
            ftp_proxy: None,
            legacy: None,
            sftp: (entry.connection == ConnectionType::Sftp).then(|| SftpSpec {
                login: Login::Password(String::new()),
                host_keys: entry.trusted_host_keys.clone(),
                options: sftp_options(&options, settings),
                no_compression_on_local_network: settings.sftp.no_compression_on_local_network,
            }),
            endpoints,
            options,
        }
    }

    /// The options of the SSH connection as it is about to be made: those
    /// of the site, with the proxy, local address and buffer sizes that
    /// every kind of connection shares.
    #[must_use]
    pub fn sftp_options(&self) -> Option<SftpOptions> {
        let sftp = self.sftp.as_ref()?;
        Some(SftpOptions {
            proxy: self.session.proxy.clone(),
            bind_address: self.session.bind_address,
            send_buffer: self.session.send_buffer,
            receive_buffer: self.session.receive_buffer,
            connect_timeout: self.session.connect_timeout,
            idle_timeout: self.session.data_idle_timeout,
            ..sftp.options.clone()
        })
    }
}

/// The options of the SSH connection that come from the site and the
/// preferences alone.
fn sftp_options(options: &SiteOptions, settings: &Settings) -> SftpOptions {
    // FlashFXP "Encryption: Use global settings / Use custom settings".
    let or_global = |own: &[String], global: &[String]| {
        if own.is_empty() {
            global.to_vec()
        } else {
            own.to_vec()
        }
    };
    SftpOptions {
        compression: options.sftp_compression,
        ciphers: or_global(&options.sftp_ciphers, &settings.sftp.ciphers),
        macs: or_global(&options.sftp_macs, &settings.sftp.macs),
        server: options.sftp_server.trim().to_owned(),
        ..SftpOptions::default()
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
        quality_of_service: connection.quality_of_service,
        // FlashFXP "After login use Clear Command Channel".
        clear_command_channel: options.clear_command_channel,
        // FlashFXP "Send NOOP command during transfer", every `SKAI` seconds.
        noop_during_transfer: options.noop_during_transfer.then(|| {
            Duration::from_secs(u64::from(
                options.noop_during_transfer_interval_seconds.max(1),
            ))
        }),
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
        ConnectionType::Sftp => Some(Scheme::Sftp),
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
            ..Credentials::default()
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
            (ConnectionType::Sftp, Ok(Protection::None)),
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
            ..Credentials::default()
        };
        assert_eq!(build(&entry, typed.clone()), pair("typed", "pw"));
        entry.user = "stored".to_owned();
        assert_eq!(build(&entry, typed), pair("stored", "pw"));
    }

    fn sftp_entry() -> SiteEntry {
        SiteEntry {
            connection: ConnectionType::Sftp,
            addresses: vec!["ssh.example.org".to_owned()],
            user: "me".to_owned(),
            trusted_host_keys: vec!["ssh-ed25519 SHA256:abc".to_owned()],
            ..SiteEntry::named("shell")
        }
    }

    #[test]
    fn an_sftp_site_becomes_an_ssh_connection() {
        let settings = Settings::new();
        let spec = ConnectionSpec::from_site(
            &sftp_entry(),
            SiteOptions::default(),
            &settings,
            password("secret"),
            &[],
        )
        .unwrap();
        assert_eq!(spec.endpoints, [("ssh.example.org".to_owned(), 22)]);
        assert_eq!(spec.protection, Protection::None);
        assert!(spec.legacy.is_none() && spec.ftp_proxy.is_none());
        let sftp = spec.sftp.as_ref().unwrap();
        assert_eq!(sftp.host_keys, ["ssh-ed25519 SHA256:abc"]);
        assert!(matches!(&sftp.login, Login::Password(password) if password == "secret"));
        // FlashFXP "Encryption: Use global settings".
        assert_eq!(sftp.options.ciphers, settings.sftp.ciphers);
        assert_eq!(sftp.options.macs, settings.sftp.macs);
        assert!(!sftp.options.compression);
        assert!(sftp.options.server.is_empty());
        assert!(sftp.no_compression_on_local_network);

        // An FTP site has none of this.
        let ftp = ConnectionSpec::from_site(
            &entry(),
            SiteOptions::default(),
            &settings,
            password("secret"),
            &[],
        )
        .unwrap();
        assert!(ftp.sftp.is_none() && ftp.sftp_options().is_none());
    }

    #[test]
    fn an_sftp_site_uses_its_own_ciphers_compression_and_server_when_it_has_them() {
        let mut settings = Settings::new();
        settings.sftp.no_compression_on_local_network = false;
        let options = SiteOptions {
            sftp_compression: true,
            sftp_ciphers: vec!["aes256-ctr".to_owned()],
            sftp_macs: vec!["hmac-sha2-512".to_owned()],
            sftp_server: " /usr/lib/sftp-server ".to_owned(),
            connect_timeout_seconds: 7,
            bind_address: "192.0.2.7".to_owned(),
            send_buffer: BufferSize::Kilobytes(64),
            receive_buffer: BufferSize::Kilobytes(128),
            ..SiteOptions::default()
        };
        let spec =
            ConnectionSpec::from_site(&sftp_entry(), options, &settings, password("pw"), &[])
                .unwrap();
        let sftp = spec.sftp.as_ref().unwrap();
        assert!(sftp.options.compression);
        assert!(!sftp.no_compression_on_local_network);
        assert_eq!(sftp.options.ciphers, ["aes256-ctr"]);
        assert_eq!(sftp.options.macs, ["hmac-sha2-512"]);
        assert_eq!(sftp.options.server, "/usr/lib/sftp-server");

        // What every kind of connection shares reaches the SSH one too.
        let ready = spec.sftp_options().unwrap();
        assert_eq!(ready.connect_timeout, Duration::from_secs(7));
        assert_eq!(ready.bind_address, Some("192.0.2.7".parse().unwrap()));
        assert_eq!(ready.send_buffer, Some(64 * 1024));
        assert_eq!(ready.receive_buffer, Some(128 * 1024));
        assert_eq!(ready.ciphers, ["aes256-ctr"]);
        assert!(ready.compression && ready.proxy.is_none());

        // Only one of the two lists set: the other is the global one.
        let options = SiteOptions {
            sftp_macs: vec!["hmac-sha1".to_owned()],
            ..SiteOptions::default()
        };
        let spec =
            ConnectionSpec::from_site(&sftp_entry(), options, &settings, password("pw"), &[])
                .unwrap();
        let sftp = spec.sftp.unwrap();
        assert_eq!(sftp.options.ciphers, settings.sftp.ciphers);
        assert_eq!(sftp.options.macs, ["hmac-sha1"]);
    }

    #[test]
    fn every_login_type_over_ssh() {
        let mut settings = Settings::new();
        settings.general.anonymous_email = "guest@example.org".to_owned();
        let build = |entry: &SiteEntry, credentials: Credentials| {
            ConnectionSpec::from_site(entry, SiteOptions::default(), &settings, credentials, &[])
                .map(|spec| spec.sftp.unwrap().login)
        };
        let key = || Credentials {
            private_key: Some("KEY TEXT".to_owned()),
            ..Credentials::default()
        };
        let mut entry = sftp_entry();

        entry.login = LoginType::Anonymous;
        assert!(matches!(
            build(&entry, Credentials::default()),
            Ok(Login::Password(password)) if password == "guest@example.org"
        ));

        for login in [LoginType::Normal, LoginType::Prompt] {
            entry.login = login;
            assert!(matches!(
                build(&entry, password("pw")),
                Ok(Login::Password(password)) if password == "pw"
            ));
            assert!(
                matches!(build(&entry, key()), Err(SpecError::NoPassword)),
                "{login:?}: a key is not what this site logs in with"
            );
        }

        // A key is enough; a password, when there is one, is the way back.
        entry.login = LoginType::Key;
        entry.private_key = "work".to_owned();
        assert!(matches!(
            build(&entry, key()),
            Ok(Login::Key { key, passphrase: None, password: None }) if key == "KEY TEXT"
        ));
        let everything = Credentials {
            password: Some("pw".to_owned()),
            key_passphrase: Some("open".to_owned()),
            ..key()
        };
        assert!(matches!(
            build(&entry, everything),
            Ok(Login::Key { passphrase: Some(passphrase), password: Some(password), .. })
                if passphrase == "open" && password == "pw"
        ));
        assert!(
            matches!(build(&entry, password("pw")), Err(SpecError::NoKey(name)) if name == "work"),
            "the key the site names has to be there"
        );

        // The agent holds the keys: nothing is needed from here.
        entry.login = LoginType::Agent;
        assert!(matches!(
            build(&entry, Credentials::default()),
            Ok(Login::Agent { socket: None })
        ));

        // The user name is asked for as with any site.
        entry.user.clear();
        assert!(matches!(
            build(&entry, Credentials::default()),
            Err(SpecError::NoUser)
        ));
    }

    #[test]
    fn an_sftp_site_goes_through_proxies_that_carry_anything_and_not_through_ftp_ones() {
        use lightfxp_config::settings::Proxy;
        let mut settings = Settings::new();
        let profile = |name: &str, kind: u8| Proxy {
            name: name.to_owned(),
            kind,
            host: "proxy.example.org".to_owned(),
            port: 1080,
            user: "pu".to_owned(),
            prompt_for_password: false,
        };
        settings.proxies.profiles = vec![
            profile("socks4", 1),
            profile("socks4a", 2),
            profile("socks5", 3),
            profile("http", 4),
            profile("ftp-user-at-host", 5),
            profile("ftp-open", 12),
        ];
        let build = |name: &str| {
            let mut entry = sftp_entry();
            entry.proxy = ProxyChoice::Named(name.to_owned());
            let credentials = Credentials {
                proxy_password: Some("pp".to_owned()),
                ..password("pw")
            };
            ConnectionSpec::from_site(&entry, SiteOptions::default(), &settings, credentials, &[])
        };
        for (name, kind) in [
            ("socks4", TunnelKind::Socks4),
            ("socks4a", TunnelKind::Socks4a),
            ("socks5", TunnelKind::Socks5),
            ("http", TunnelKind::Http),
        ] {
            let spec = build(name).unwrap();
            let tunnel = spec.sftp_options().unwrap().proxy.unwrap();
            assert_eq!(tunnel.kind, kind, "{name}");
            assert_eq!(
                (
                    tunnel.host.as_str(),
                    tunnel.port,
                    tunnel.user.as_str(),
                    tunnel.password.as_str()
                ),
                ("proxy.example.org", 1080, "pu", "pp")
            );
        }
        for name in ["ftp-user-at-host", "ftp-open"] {
            assert!(
                matches!(build(name), Err(SpecError::FtpProxyForSftp(refused)) if refused == name),
                "{name}: an FTP proxy cannot carry SSH"
            );
        }
        // The same profiles still serve an FTP site.
        let mut ftp = entry();
        ftp.proxy = ProxyChoice::Named("ftp-open".to_owned());
        let spec =
            ConnectionSpec::from_site(&ftp, SiteOptions::default(), &settings, password("pw"), &[])
                .unwrap();
        assert!(spec.ftp_proxy.is_some());
    }

    #[test]
    fn an_sftp_address_typed_by_hand() {
        let settings = Settings::new();
        let site = Site::parse("sftp://me:secret@ssh.example.org/home/me/").unwrap();
        let spec = ConnectionSpec::from_address(&site, &settings, &[]);
        assert_eq!(spec.endpoints, [("ssh.example.org".to_owned(), 22)]);
        assert_eq!(spec.remote_path, b"/home/me/");
        let sftp = spec.sftp.as_ref().unwrap();
        assert!(matches!(&sftp.login, Login::Password(password) if password == "secret"));
        assert!(
            sftp.host_keys.is_empty(),
            "nothing is trusted before it is seen"
        );

        let other_port = Site::parse("sftp://me@ssh.example.org:2222").unwrap();
        let spec = ConnectionSpec::from_address(&other_port, &settings, &[]);
        assert_eq!(spec.endpoints, [("ssh.example.org".to_owned(), 2222)]);
        assert!(
            ConnectionSpec::from_address(
                &Site::parse("ftp://me@ftp.example.org").unwrap(),
                &settings,
                &[]
            )
            .sftp
            .is_none()
        );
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
    fn noops_during_transfers_and_the_clear_command_channel_are_for_sites_that_ask() {
        let usual = session_options(&SiteOptions::default(), &Connection::default(), 21, true);
        assert_eq!(usual.noop_during_transfer, None);
        assert!(!usual.clear_command_channel);

        let asking = SiteOptions {
            noop_during_transfer: true,
            clear_command_channel: true,
            ..SiteOptions::default()
        };
        let asked = session_options(&asking, &Connection::default(), 21, true);
        assert_eq!(
            asked.noop_during_transfer,
            Some(Duration::from_secs(45)),
            "FlashFXP's interval unless another is set"
        );
        assert!(asked.clear_command_channel);
        // The interval of the site; never none at all.
        for (seconds, every) in [(10, 10), (0, 1)] {
            let options = SiteOptions {
                noop_during_transfer_interval_seconds: seconds,
                ..asking.clone()
            };
            assert_eq!(
                session_options(&options, &Connection::default(), 21, true).noop_during_transfer,
                Some(Duration::from_secs(every))
            );
        }
        // An interval alone sends nothing.
        let interval_only = SiteOptions {
            noop_during_transfer_interval_seconds: 5,
            ..SiteOptions::default()
        };
        assert_eq!(
            session_options(&interval_only, &Connection::default(), 21, true).noop_during_transfer,
            None
        );
    }

    #[test]
    fn the_network_friendly_mark_of_the_preferences_reaches_every_session() {
        let options = SiteOptions::default();
        assert!(!session_options(&options, &Connection::default(), 21, false).quality_of_service);
        let friendly = Connection {
            quality_of_service: true,
            ..Connection::default()
        };
        for (port, encrypted) in [(21, false), (990, true), (1337, true)] {
            assert!(
                session_options(&options, &friendly, port, encrypted).quality_of_service,
                "{port}"
            );
        }
    }

    #[test]
    fn only_an_encrypted_ftp_connection_can_be_marked_for_the_legacy_backend() {
        let settings = Settings::default();
        let address =
            |text: &str| ConnectionSpec::from_address(&Site::parse(text).unwrap(), &settings, &[]);
        for encrypted in ["ftpes://old.example.net", "ftps://old.example.net"] {
            let mut spec = address(encrypted);
            assert!(spec.legacy.is_none());
            assert_eq!(spec.allow_legacy_tls(), LEGACY_TLS_AVAILABLE, "{encrypted}");
            assert_eq!(
                spec.legacy,
                LEGACY_TLS_AVAILABLE.then(LegacyTls::widest),
                "{encrypted}"
            );
        }
        for other in ["ftp://old.example.net", "sftp://old.example.net"] {
            let mut spec = address(other);
            assert!(!spec.allow_legacy_tls(), "{other}");
            assert!(spec.legacy.is_none(), "{other}");
        }
        // A site that says what it wants keeps it.
        let mut spec = address("ftpes://old.example.net");
        let chosen = LegacyTls {
            oldest: TlsFloor::Tls11,
            ciphers: "AES128-SHA".to_owned(),
        };
        spec.legacy = Some(chosen.clone());
        if spec.allow_legacy_tls() {
            assert_eq!(spec.legacy, Some(chosen));
        }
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
            let built = spec(&entry, options.clone());
            if LEGACY_TLS_AVAILABLE {
                let legacy = built
                    .unwrap()
                    .legacy
                    .expect("marked for the legacy backend");
                assert_eq!(legacy.oldest, options.tls_minimum_version);
                assert_eq!(legacy.ciphers, options.tls_ciphers);
            } else {
                assert_eq!(built.unwrap_err(), SpecError::LegacyTls);
            }
            // Without encryption those options mean nothing and block nothing.
            let mut plain = entry.clone();
            plain.connection = ConnectionType::Ftp;
            assert_eq!(spec(&plain, options).unwrap().legacy, None);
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
        assert_eq!(scheme_of(ConnectionType::Sftp), Some(Scheme::Sftp));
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

    // ---- Proxies ------------------------------------------------------------

    fn with_profiles() -> Settings {
        use lightfxp_config::settings::Proxy;
        let mut settings = Settings::new();
        for kind in 0..=15u8 {
            settings.proxies.profiles.push(Proxy {
                name: format!("type-{kind}"),
                kind,
                host: "proxy.example.org".to_owned(),
                port: 1080,
                user: "fw".to_owned(),
                prompt_for_password: false,
            });
        }
        settings.proxies.profiles.push(Proxy {
            name: "asks".to_owned(),
            kind: 3,
            host: "proxy.example.org".to_owned(),
            port: 1080,
            user: "fw".to_owned(),
            prompt_for_password: true,
        });
        settings
    }

    fn via(
        settings: &Settings,
        choice: ProxyChoice,
        proxy_password: Option<&str>,
    ) -> Result<ConnectionSpec, SpecError> {
        let mut entry = entry();
        entry.proxy = choice;
        let credentials = Credentials {
            password: Some("secret".to_owned()),
            proxy_password: proxy_password.map(str::to_owned),
            ..Credentials::default()
        };
        ConnectionSpec::from_site(&entry, SiteOptions::default(), settings, credentials, &[])
    }

    #[test]
    fn every_proxy_type_of_flashfxp_becomes_the_right_kind_of_proxy() {
        let settings = with_profiles();
        let named = |kind: u8| {
            via(
                &settings,
                ProxyChoice::Named(format!("type-{kind}")),
                Some("fwpass"),
            )
            .unwrap()
        };

        let direct = named(0);
        assert!(direct.session.proxy.is_none() && direct.ftp_proxy.is_none());

        for (number, kind) in [
            (1, TunnelKind::Socks4),
            (2, TunnelKind::Socks4a),
            (3, TunnelKind::Socks5),
            (4, TunnelKind::Http),
        ] {
            let spec = named(number);
            let tunnel = spec
                .session
                .proxy
                .unwrap_or_else(|| panic!("type {number} carries any connection"));
            assert_eq!(tunnel.kind, kind);
            assert_eq!(
                (tunnel.host.as_str(), tunnel.port),
                ("proxy.example.org", 1080)
            );
            assert_eq!(
                (tunnel.user.as_str(), tunnel.password.as_str()),
                ("fw", "fwpass")
            );
            assert!(spec.ftp_proxy.is_none());
        }
        for number in 5..=15u8 {
            let spec = named(number);
            let proxy = spec
                .ftp_proxy
                .unwrap_or_else(|| panic!("type {number} speaks FTP"));
            assert_eq!(proxy.kind.number(), number);
            assert_eq!(
                (proxy.user.as_str(), proxy.password.as_str()),
                ("fw", "fwpass")
            );
            assert!(spec.session.proxy.is_none());
        }
    }

    #[test]
    fn a_site_uses_the_default_proxy_its_own_or_none() {
        let mut settings = with_profiles();
        let kind = |spec: ConnectionSpec| spec.session.proxy.map(|tunnel| tunnel.kind);

        // No default: "global" is a direct connection.
        assert_eq!(
            kind(via(&settings, ProxyChoice::Global, None).unwrap()),
            None
        );

        settings.proxies.default_profile = "type-3".to_owned();
        assert_eq!(
            kind(via(&settings, ProxyChoice::Global, None).unwrap()),
            Some(TunnelKind::Socks5)
        );
        assert_eq!(
            kind(via(&settings, ProxyChoice::None, None).unwrap()),
            None,
            "the site says: no proxy"
        );
        assert_eq!(
            kind(via(&settings, ProxyChoice::Named("type-4".to_owned()), None).unwrap()),
            Some(TunnelKind::Http),
            "the site's own choice wins over the default"
        );
        assert_eq!(
            ConnectionSpec::proxy_profile(&settings, &ProxyChoice::Global),
            Some("type-3")
        );
        assert_eq!(
            ConnectionSpec::proxy_profile(&settings, &ProxyChoice::None),
            None
        );
    }

    #[test]
    fn proxy_profiles_that_cannot_be_used_are_refused_not_ignored() {
        let mut settings = with_profiles();
        assert_eq!(
            via(&settings, ProxyChoice::Named("gone".to_owned()), None).unwrap_err(),
            SpecError::NoSuchProxy("gone".to_owned())
        );
        settings.proxies.default_profile = "also gone".to_owned();
        assert_eq!(
            via(&settings, ProxyChoice::Global, None).unwrap_err(),
            SpecError::NoSuchProxy("also gone".to_owned()),
            "a connection must not quietly go direct when a proxy was asked for"
        );
        settings.proxies.profiles[5].kind = 99;
        assert!(matches!(
            via(&settings, ProxyChoice::Named("type-5".to_owned()), None).unwrap_err(),
            SpecError::NoSuchProxy(_)
        ));

        // "Prompt": without a password the connection is not attempted.
        assert_eq!(
            via(&settings, ProxyChoice::Named("asks".to_owned()), None).unwrap_err(),
            SpecError::NoProxyPassword("asks".to_owned())
        );
        let asked = via(
            &settings,
            ProxyChoice::Named("asks".to_owned()),
            Some("typed"),
        )
        .unwrap();
        assert_eq!(asked.session.proxy.unwrap().password, "typed");
        // A stored-password profile with nothing stored logs in with an empty one.
        let empty = via(&settings, ProxyChoice::Named("type-3".to_owned()), None).unwrap();
        assert_eq!(empty.session.proxy.unwrap().password, "");
    }

    #[test]
    fn a_typed_address_can_be_routed_through_the_default_proxy() {
        let mut settings = with_profiles();
        settings.proxies.default_profile = "type-2".to_owned();
        let site = Site::parse("ftp://u:p@host.example.org/").unwrap();
        let spec = ConnectionSpec::from_address(&site, &settings, &[]);
        assert!(spec.session.proxy.is_none(), "not until asked");
        let spec = spec
            .through(&settings, &ProxyChoice::Global, Some("fwpass"))
            .unwrap();
        assert_eq!(spec.session.proxy.unwrap().kind, TunnelKind::Socks4a);
    }

    #[test]
    fn compression_in_every_combination() {
        for list in [false, true] {
            for upload in [false, true] {
                for download in [false, true] {
                    for skip_local in [false, true] {
                        let options = SiteOptions {
                            mode_z_list: list,
                            mode_z_upload: upload,
                            mode_z_download: download,
                            ..SiteOptions::default()
                        };
                        let mut settings = Settings::new();
                        settings.transfer.no_mode_z_on_local_network = skip_local;
                        settings.transfer.mode_z_level = 9;
                        let credentials = password("pw");
                        let session = ConnectionSpec::from_site(
                            &entry(),
                            options,
                            &settings,
                            credentials,
                            &[],
                        )
                        .unwrap()
                        .session;
                        assert_eq!(
                            (
                                session.compress_listings,
                                session.compress_uploads,
                                session.compress_downloads,
                                session.compress_on_local_network,
                                session.compression_level
                            ),
                            (list, upload, download, !skip_local, 9)
                        );
                    }
                }
            }
        }
        // Off unless asked for, as in FlashFXP.
        let session = spec(&entry(), SiteOptions::default()).unwrap().session;
        assert!(
            !session.compress_listings && !session.compress_uploads && !session.compress_downloads
        );
    }
}
