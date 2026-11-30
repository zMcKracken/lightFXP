// SPDX-License-Identifier: GPL-3.0-or-later

//! The options that apply to a site and can be set at three levels: for
//! everything, for a group of sites, for one site.
//!
//! [`SiteOptions`] holds a value for every option; its `Default` is what a
//! fresh installation uses. [`SiteOverrides`] holds only the options someone
//! chose to set at a narrower level. [`resolve`] folds overrides onto the
//! global values, outermost group first, the site last, the way FlashFXP's
//! "(Global)" and "Use global settings" choices work.

use crate::choices::{
    BufferSize, CaseConversion, CharacterEncoding, DataMode, KeepAliveCommand, ListCommand,
    ListParameters, PassiveAddress, Pret, ResumeSupport, SftpVersion, SiteToSiteMethod, TlsFloor,
};
use crate::rules::{SkipEntry, TransferRules};

impl SiteOptions {
    /// The options in groups, as the Site Manager lays them out: the name
    /// of each group and the first option in it. A group runs up to the
    /// next one's first option.
    pub const GROUPS: &'static [(&'static str, &'static str)] = &[
        ("listing", "list_command"),
        ("data", "data_mode"),
        ("connection", "connect_timeout_seconds"),
        ("keep_alive", "keep_alive"),
        ("encryption", "secure_listing"),
        ("transfer", "download_limit_kbps"),
        ("browsing", "synchronized_browsing"),
        ("sftp", "sftp_version"),
        ("glftpd", "kill_ghost_logins"),
    ];

    /// The group an option belongs to.
    #[must_use]
    pub fn group_of(key: &str) -> &'static str {
        let position = |name: &str| Self::KEYS.iter().position(|known| *known == name);
        let Some(at) = position(key) else {
            return "";
        };
        Self::GROUPS
            .iter()
            .rev()
            .find(|(_, first)| position(first).is_some_and(|start| start <= at))
            .map_or("", |(group, _)| group)
    }
}

inheritable! {
    /// Every per-site option with a value.
    SiteOptions,
    /// The per-site options someone chose to set for a group or a site.
    SiteOverrides {
        // ---- Listing ---------------------------------------------------
        /// FlashFXP "List command".
        list_command: ListCommand = ListCommand::Auto,
        /// FlashFXP "List parameters". Used with `LIST` and `STAT -l`.
        list_parameters: ListParameters = ListParameters::ShowHidden,
        /// FlashFXP "Cache directories".
        cache_directories: bool = true,
        /// FlashFXP "Folder Cache: Refresh on file transfer".
        cache_refresh_on_transfer: bool = false,
        /// FlashFXP "Folder Cache: Expire after N Minutes". Zero never expires.
        cache_expiry_minutes: u32 = 30,
        /// FlashFXP "Character Encoding".
        character_encoding: CharacterEncoding = CharacterEncoding::Auto,
        /// FlashFXP "Strict character encoding".
        strict_character_encoding: bool = false,
        /// FlashFXP "Site does not support FEAT command", inverted.
        use_feat: bool = true,

        // ---- Data connection -------------------------------------------
        /// FlashFXP "Data Connection mode".
        data_mode: DataMode = DataMode::Passive,
        /// FlashFXP "Use site IP for passive mode connections".
        passive_address: PassiveAddress = PassiveAddress::Auto,
        /// FlashFXP "Force custom IP address in active mode": announce
        /// [`crate::settings::Connection::active_address`] in `PORT`.
        use_active_address: bool = false,
        /// FlashFXP "Resume Support".
        resume_support: ResumeSupport = ResumeSupport::Auto,
        /// FlashFXP "Use APPE to resume uploads".
        resume_uploads_with_appe: bool = false,
        /// When `PRET` is sent. LightFXP extension.
        pret: Pret = Pret::Auto,
        /// FlashFXP "Compression (MODE Z): List".
        mode_z_list: bool = false,
        /// FlashFXP "Compression (MODE Z): Upload".
        mode_z_upload: bool = false,
        /// FlashFXP "Compression (MODE Z): Download".
        mode_z_download: bool = false,
        /// FlashFXP "Compression (MODE Z): FXP".
        mode_z_site_to_site: bool = false,

        // ---- Connection ------------------------------------------------
        /// FlashFXP "Connection Connect timeout", in seconds.
        connect_timeout_seconds: u32 = 30,
        /// FlashFXP "Retry Delay" / "Connect retry delay", in seconds.
        retry_delay_seconds: u32 = 10,
        /// FlashFXP "Retry Count" / "Connect retry count".
        retry_count: u32 = 5,
        /// FlashFXP "Bind Socket to IP". Empty for the default address.
        bind_address: String = String::new(),
        /// FlashFXP "Ident User ID". Empty to use the global one.
        ident_user: String = String::new(),
        /// FlashFXP "TCP/IP Buffer Size: Send".
        send_buffer: BufferSize = BufferSize::Default,
        /// FlashFXP "TCP/IP Buffer Size: Receive".
        receive_buffer: BufferSize = BufferSize::Default,

        // ---- Keep alive ------------------------------------------------
        /// FlashFXP "Send anti-idle keep alive" / "Enable Global keep Alives".
        keep_alive: bool = false,
        /// FlashFXP "Keep Alives Command".
        keep_alive_command: KeepAliveCommand = KeepAliveCommand::Noop,
        /// FlashFXP "Interval (seconds)".
        keep_alive_interval_seconds: u32 = 120,
        /// FlashFXP "Stop sending Keep Alives after N minutes". Zero never stops.
        keep_alive_stop_after_minutes: u32 = 0,
        /// FlashFXP "Send NOOP command during transfer (not recommended)".
        noop_during_transfer: bool = false,
        /// FlashFXP `[proxy] SKAI`: the interval of those `NOOP`s, in seconds.
        noop_during_transfer_interval_seconds: u32 = 45,

        // ---- Encryption ------------------------------------------------
        /// FlashFXP "Secure file listing". On by default here, off in FlashFXP.
        secure_listing: bool = true,
        /// FlashFXP "Secure File Transfers". On by default here.
        secure_transfers: bool = true,
        /// FlashFXP "Secure site to site transfers". On by default here.
        secure_site_to_site: bool = true,
        /// What to do when a site-to-site transfer cannot be encrypted: send
        /// the data in the clear instead of failing. LightFXP extension.
        allow_clear_site_to_site: bool = false,
        /// FlashFXP "Turn off fingerprinting checking on data connection", inverted.
        check_data_certificate: bool = true,
        /// FlashFXP "After login use Clear Command Channel".
        clear_command_channel: bool = false,
        /// FlashFXP "Use Compression" (TLS level). Needs the legacy backend.
        tls_compression: bool = false,
        /// FlashFXP "Ciphers": an OpenSSL cipher string. Needs the legacy backend.
        tls_ciphers: String = String::new(),
        /// FlashFXP "Protocol version" for FTPS, as a floor.
        tls_minimum_version: TlsFloor = TlsFloor::Tls12,

        // ---- Transfer --------------------------------------------------
        /// FlashFXP "Speed Limits: Download", in KB/s. Zero is unlimited.
        download_limit_kbps: u32 = 0,
        /// FlashFXP "Speed Limits: Upload", in KB/s. Zero is unlimited.
        upload_limit_kbps: u32 = 0,
        /// FlashFXP "Filename Case Conversion: Upload".
        case_conversion_upload: CaseConversion = CaseConversion::None,
        /// FlashFXP "Filename Case Conversion: Download".
        case_conversion_download: CaseConversion = CaseConversion::None,
        /// FlashFXP "Filename Case Conversion: Site to Site".
        case_conversion_site_to_site: CaseConversion = CaseConversion::None,
        /// FlashFXP "Site to site method".
        site_to_site_method: SiteToSiteMethod = SiteToSiteMethod::Direct,
        /// FlashFXP "Transfer From (RETR) Active Mode (PORT)".
        source_uses_active_mode: bool = false,
        /// FlashFXP "Transfer To (STOR) Passive Mode (PASV)".
        target_uses_passive_mode: bool = false,
        /// Transfers at once over separate connections. LightFXP extension;
        /// FlashFXP transfers one file at a time.
        simultaneous_transfers: u8 = 1,
        /// FlashFXP "Use skiplist".
        use_skiplist: bool = true,
        /// FlashFXP "File Transfer Rules: Custom Skiplist": entries used
        /// together with the global skip list.
        skiplist: Vec<SkipEntry> = Vec::new(),
        /// FlashFXP "File Transfer Rules: Custom Rules".
        transfer_rules: TransferRules = TransferRules::default(),

        // ---- Browsing --------------------------------------------------
        /// FlashFXP "Activate synchronized browsing on connect".
        synchronized_browsing: bool = false,
        /// FlashFXP "Copy URL - Mapping: HTTP URL".
        http_url: String = String::new(),
        /// FlashFXP "Copy URL - Mapping: Server Web Root Path".
        http_root_path: String = String::new(),

        // ---- SFTP ------------------------------------------------------
        /// FlashFXP "Protocol version" for SFTP.
        sftp_version: SftpVersion = SftpVersion::Auto,
        /// FlashFXP "SFTP: Enable Compression".
        sftp_compression: bool = false,
        /// FlashFXP "Encryption: Use custom settings": ciphers offered, in
        /// order. Empty for the global list.
        sftp_ciphers: Vec<String> = Vec::new(),
        /// The MACs offered, in order. Empty for the global list.
        sftp_macs: Vec<String> = Vec::new(),
        /// FlashFXP custom SFTP server: the subsystem or binary to start.
        sftp_server: String = String::new(),

        // ---- glftpd ----------------------------------------------------
        /// When the site says the account has too many connections, log in
        /// again as `!user`: glftpd then drops the connections of the account
        /// that have sat idle for more than a second or so, which includes
        /// another pane or another program left connected. LightFXP extension.
        kill_ghost_logins: bool = false,
    }
}

/// The options in effect for a site: the global values, then each enclosing
/// group's overrides from the outermost in, then the site's own.
#[must_use]
pub fn resolve<'a>(
    global: &SiteOptions,
    groups: impl IntoIterator<Item = &'a SiteOverrides>,
    site: &SiteOverrides,
) -> SiteOptions {
    let mut options = global.clone();
    for group in groups {
        group.apply_to(&mut options);
    }
    site.apply_to(&mut options);
    options
}

impl SiteOptions {
    /// Whether these options need what the default TLS backend refuses to
    /// do, which makes the site a legacy one.
    #[must_use]
    pub fn needs_legacy_tls(&self) -> bool {
        matches!(self.tls_minimum_version, TlsFloor::Tls10 | TlsFloor::Tls11)
            || self.tls_compression
            || !self.tls_ciphers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_is_described_and_belongs_to_a_group() {
        use crate::describe::Kind;
        let described = SiteOptions::described();
        assert_eq!(described.len(), SiteOptions::KEYS.len());
        for (option, key) in described.iter().zip(SiteOptions::KEYS) {
            assert_eq!(option.key, *key);
            assert!(!option.label().is_empty(), "{key} has a label");
            assert!(
                !SiteOptions::group_of(key).is_empty(),
                "{key} is in a group"
            );
        }
        // The groups start where they say, in the order of the file.
        let starts: Vec<usize> = SiteOptions::GROUPS
            .iter()
            .map(|(group, first)| {
                SiteOptions::KEYS
                    .iter()
                    .position(|key| key == first)
                    .unwrap_or_else(|| panic!("{group} starts at {first}, which does not exist"))
            })
            .collect();
        assert!(
            starts.is_sorted() && starts.first() == Some(&0),
            "{starts:?}"
        );
        assert_eq!(SiteOptions::group_of("list_command"), "listing");
        assert_eq!(SiteOptions::group_of("use_feat"), "listing");
        assert_eq!(SiteOptions::group_of("pret"), "data");
        assert_eq!(SiteOptions::group_of("sftp_ciphers"), "sftp");
        assert_eq!(SiteOptions::group_of("kill_ghost_logins"), "glftpd");
        assert_eq!(SiteOptions::group_of("no_such_option"), "");

        // How a few of them are edited.
        let kind = |key: &str| {
            described
                .iter()
                .find(|option| option.key == key)
                .unwrap()
                .kind
                .clone()
        };
        assert_eq!(kind("cache_directories"), Kind::Toggle);
        assert_eq!(
            kind("cache_expiry_minutes"),
            Kind::Number {
                max: u64::from(u32::MAX)
            }
        );
        assert_eq!(kind("sftp_server"), Kind::Text);
        assert_eq!(kind("sftp_ciphers"), Kind::List);
        assert_eq!(
            kind("data_mode"),
            Kind::Choice(vec!["passive".to_owned(), "active".to_owned()])
        );
        assert_eq!(kind("send_buffer"), Kind::Other);
    }

    #[test]
    fn defaults_are_safe() {
        let options = SiteOptions::default();
        assert!(options.secure_listing && options.secure_transfers && options.secure_site_to_site);
        assert!(options.check_data_certificate && !options.allow_clear_site_to_site);
        assert_eq!(options.tls_minimum_version, TlsFloor::Tls12);
        assert!(!options.needs_legacy_tls());
        assert_eq!(
            options.simultaneous_transfers, 1,
            "one transfer at a time, like FlashFXP"
        );
    }

    #[test]
    fn overrides_apply_in_order() {
        let global = SiteOptions::default();
        let outer = SiteOverrides {
            retry_count: Some(9),
            data_mode: Some(DataMode::Active),
            ..SiteOverrides::default()
        };
        let inner = SiteOverrides {
            retry_count: Some(2),
            ..SiteOverrides::default()
        };
        let site = SiteOverrides {
            list_command: Some(ListCommand::StatL),
            ..SiteOverrides::default()
        };

        let resolved = resolve(&global, [&outer, &inner], &site);
        assert_eq!(
            resolved.retry_count, 2,
            "the inner group wins over the outer one"
        );
        assert_eq!(
            resolved.data_mode,
            DataMode::Active,
            "the outer group's value is inherited"
        );
        assert_eq!(
            resolved.list_command,
            ListCommand::StatL,
            "the site's own value wins"
        );
        assert_eq!(
            resolved.connect_timeout_seconds, global.connect_timeout_seconds,
            "everything else is global"
        );
    }

    #[test]
    fn empty_overrides_change_nothing_and_say_so() {
        let overrides = SiteOverrides::default();
        assert!(overrides.is_empty());
        assert!(overrides.overridden().is_empty());
        assert_eq!(
            resolve(&SiteOptions::default(), [], &overrides),
            SiteOptions::default()
        );

        let one = SiteOverrides {
            keep_alive: Some(true),
            ..SiteOverrides::default()
        };
        assert!(!one.is_empty());
        assert_eq!(one.overridden(), ["keep_alive"]);
    }

    #[test]
    fn overrides_are_written_sparsely() {
        let overrides = SiteOverrides {
            pret: Some(Pret::Always),
            ..SiteOverrides::default()
        };
        let text = toml::to_string(&overrides).unwrap();
        assert_eq!(text.trim(), "pret = \"always\"");
        assert_eq!(toml::from_str::<SiteOverrides>(&text).unwrap(), overrides);
        assert_eq!(
            toml::to_string(&SiteOverrides::default()).unwrap().trim(),
            ""
        );
    }

    #[test]
    fn options_round_trip_through_a_file() {
        let options = SiteOptions {
            list_parameters: ListParameters::Custom("-la".to_owned()),
            send_buffer: BufferSize::Kilobytes(256),
            sftp_ciphers: vec!["aes256-gcm@openssh.com".to_owned()],
            ..SiteOptions::default()
        };
        let text = toml::to_string(&options).unwrap();
        assert_eq!(toml::from_str::<SiteOptions>(&text).unwrap(), options);
    }

    #[test]
    fn unknown_and_missing_keys_are_tolerated() {
        // A file written by a newer version, or trimmed by hand.
        let options: SiteOptions =
            toml::from_str("retry_count = 3\nnot_a_setting_yet = true\n").unwrap();
        assert_eq!(options.retry_count, 3);
        assert_eq!(
            options.retry_delay_seconds,
            SiteOptions::default().retry_delay_seconds
        );
    }

    #[test]
    fn legacy_detection() {
        let legacy = |change: fn(&mut SiteOptions)| {
            let mut options = SiteOptions::default();
            change(&mut options);
            options.needs_legacy_tls()
        };
        assert!(legacy(|o| o.tls_minimum_version = TlsFloor::Tls10));
        assert!(legacy(|o| o.tls_minimum_version = TlsFloor::Tls11));
        assert!(legacy(|o| o.tls_compression = true));
        assert!(legacy(|o| o.tls_ciphers = "AES256-SHA".to_owned()));
        assert!(!legacy(|o| o.tls_minimum_version = TlsFloor::Tls13));
    }

    #[test]
    fn key_names_are_exposed() {
        assert!(SiteOptions::KEYS.contains(&"list_command"));
        assert!(SiteOptions::KEYS.contains(&"kill_ghost_logins"));
        assert!(SiteOptions::KEYS.len() > 50);
    }
}
