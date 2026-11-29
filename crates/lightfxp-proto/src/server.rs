// SPDX-License-Identifier: GPL-3.0-or-later

//! Recognising the server software, and what is known about each kind.
//!
//! `FEAT` is advisory and incomplete (glftpd supports `SITE XDUPE` without
//! announcing it, vsftpd supports `AUTH TLS` without announcing it), and
//! servers differ in ways no command reveals. This module turns "which server
//! is this" into data the session can consult instead of scattering
//! server-specific conditions through the code.
//!
//! Everything stated here was observed against the servers in the project's
//! test lab (see `lab/NOTES.md`); kinds that were not observed carry only
//! conservative defaults.

use crate::feat::Features;
use crate::reply::Reply;

/// The server software on the other end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServerKind {
    /// glftpd.
    Glftpd,
    /// DrFTPD: a master that hands data connections to slaves.
    Drftpd,
    /// ProFTPD.
    ProFtpd,
    /// Pure-FTPd.
    PureFtpd,
    /// vsftpd.
    Vsftpd,
    /// ioFTPD (Windows).
    IoFtpd,
    /// Serv-U.
    ServU,
    /// Microsoft IIS FTP service.
    MicrosoftIis,
    /// FileZilla Server.
    FileZillaServer,
    /// Nothing recognisable.
    Unknown,
}

/// How a file's modification time can be set on a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetModificationTime {
    /// `MFMT <time> <path>` (RFC draft, widely implemented).
    Mfmt,
    /// `MDTM <time> <path>`: the non-standard two-argument form.
    MdtmWithTime,
    /// The server offers no way to set it.
    Unsupported,
    /// Not known for this server; decide from `FEAT`.
    AskFeatures,
}

/// Words that identify the software in a default greeting, lower-cased.
const BY_GREETING: [(&str, ServerKind); 9] = [
    ("glftpd", ServerKind::Glftpd),
    ("drftpd", ServerKind::Drftpd),
    ("proftpd", ServerKind::ProFtpd),
    ("pure-ftpd", ServerKind::PureFtpd),
    ("vsftpd", ServerKind::Vsftpd),
    ("ioftpd", ServerKind::IoFtpd),
    ("serv-u", ServerKind::ServU),
    ("microsoft ftp service", ServerKind::MicrosoftIis),
    ("filezilla server", ServerKind::FileZillaServer),
];

fn lowercase_text(reply: &Reply) -> String {
    reply.text_lossy().to_ascii_lowercase()
}

impl ServerKind {
    /// Identifies the server from its greeting, its `SYST` reply and its `FEAT` reply.
    ///
    /// The greeting names the software on a default installation, but sites
    /// often replace it, so the shape of `FEAT` is the fallback. `SYST` alone
    /// is nearly useless: most Unix servers answer `UNIX Type: L8`.
    #[must_use]
    pub fn detect(greeting: Option<&Reply>, syst: Option<&Reply>, features: &Features) -> Self {
        let greeting = greeting.map_or_else(String::new, lowercase_text);
        let syst = syst.map_or_else(String::new, lowercase_text);

        if let Some((_, kind)) = BY_GREETING
            .iter()
            .find(|(needle, _)| greeting.contains(needle))
        {
            return *kind;
        }

        // Feature sets that only one server produces.
        if features.has("CEPR") && features.cpsv() && features.sscn() {
            return Self::Glftpd;
        }
        if features.pret() && features.cpsv() && features.sscn() {
            return Self::Drftpd;
        }
        if features.has("ESTA") && features.has("ESTP") {
            return Self::PureFtpd;
        }
        if features.has("MFF") && features.has("SSCN") {
            return Self::ProFtpd;
        }
        if syst.contains("windows_nt") {
            return Self::MicrosoftIis;
        }
        Self::Unknown
    }

    /// Whether `PRET` must be sent before `PASV`/`CPSV` even though that is
    /// also announced in `FEAT`. Only a distributed server needs it.
    #[must_use]
    pub const fn requires_pret(self) -> bool {
        matches!(self, Self::Drftpd)
    }

    /// Whether `SITE XDUPE` works even when `FEAT` does not list it.
    #[must_use]
    pub const fn xdupe_unannounced(self) -> bool {
        matches!(self, Self::Glftpd)
    }

    /// Whether listing over the control connection with `STAT -l` is the
    /// natural choice: it is fast and the server has no `MLSD`.
    #[must_use]
    pub const fn prefers_stat_listing(self) -> bool {
        matches!(self, Self::Glftpd)
    }

    /// Whether the address in a `227` reply may legitimately name a host other
    /// than the one the control connection goes to.
    #[must_use]
    pub const fn data_host_may_differ(self) -> bool {
        matches!(self, Self::Drftpd)
    }

    /// Whether `SSCN ON` is refused until `PROT P` has been sent.
    #[must_use]
    pub const fn sscn_needs_prot_first(self) -> bool {
        matches!(self, Self::Drftpd)
    }

    /// Whether the reply to `SSCN` tells the resulting state. Where it does
    /// not, the client must remember what it last sent.
    #[must_use]
    pub const fn sscn_reply_reflects_state(self) -> bool {
        !matches!(self, Self::Glftpd)
    }

    /// Whether, as the sending side of a TLS-protected site-to-site transfer
    /// in TLS-client role, this server is known to leave the receiver with a
    /// truncated file while itself reporting success.
    ///
    /// Observed with glftpd in its stock configuration and with ProFTPD
    /// sending to vsftpd. When this is true, give the TLS-client role to the
    /// receiving server if at all possible.
    #[must_use]
    pub const fn may_truncate_as_tls_client_sender(self) -> bool {
        matches!(self, Self::Glftpd | Self::ProFtpd)
    }

    /// How to set a file's modification time.
    #[must_use]
    pub const fn set_modification_time(self) -> SetModificationTime {
        match self {
            Self::Glftpd | Self::Drftpd => SetModificationTime::Unsupported,
            Self::ProFtpd | Self::PureFtpd => SetModificationTime::Mfmt,
            Self::Vsftpd => SetModificationTime::MdtmWithTime,
            Self::IoFtpd
            | Self::ServU
            | Self::MicrosoftIis
            | Self::FileZillaServer
            | Self::Unknown => SetModificationTime::AskFeatures,
        }
    }

    /// Whether to attempt `AUTH TLS` even though `FEAT` does not list it.
    ///
    /// vsftpd omits it while supporting it, and a server whose kind is unknown
    /// may do the same, so the only kinds excluded are those known to
    /// announce it reliably.
    #[must_use]
    pub const fn auth_tls_may_be_unannounced(self) -> bool {
        !matches!(
            self,
            Self::Glftpd | Self::Drftpd | Self::ProFtpd | Self::PureFtpd
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reply::ReplyParser;

    fn reply(lines: &[&str]) -> Reply {
        let mut parser = ReplyParser::new();
        let mut result = None;
        for line in lines {
            result = parser.push_line(line.as_bytes()).unwrap();
        }
        result.expect("lines must form one complete reply")
    }

    fn features(lines: &[&str]) -> Features {
        let mut all = vec!["211-Features:"];
        all.extend_from_slice(lines);
        all.push("211 End");
        Features::from_reply(&reply(&all))
    }

    fn detect(greeting: &[&str], feat: &[&str]) -> ServerKind {
        let syst = reply(&["215 UNIX Type: L8"]);
        ServerKind::detect(Some(&reply(greeting)), Some(&syst), &features(feat))
    }

    #[test]
    fn default_greetings_seen_in_the_lab() {
        let cases: [(&[&str], ServerKind); 5] = [
            (
                &[
                    "220 MY SITE NAME (glFTPd 2.17 [2.17] (39d7523) (Oct 20 2026) 64BiT Linux +TLS(OpenSSL 4.0.3 29 Sep 2026) +SSP +zlib-ng(2.3.3)) ready.",
                ],
                ServerKind::Glftpd,
            ),
            (
                &["220 DrFTPD 4.0.12-git https://github.com/drftpd-ng/drftpd"],
                ServerKind::Drftpd,
            ),
            (
                &["220 ProFTPD Server (lab-proftpd) [10.213.77.21]"],
                ServerKind::ProFtpd,
            ),
            (
                &[
                    "220---------- Welcome to Pure-FTPd [privsep] [TLS] ----------",
                    "220-You are user number 2 of 25 allowed.",
                    "220 You will be disconnected after 15 minutes of inactivity.",
                ],
                ServerKind::PureFtpd,
            ),
            (&["220 (vsFTPd 3.0.5)"], ServerKind::Vsftpd),
        ];
        for (greeting, expected) in cases {
            assert_eq!(detect(greeting, &[]), expected, "{greeting:?}");
        }
    }

    #[test]
    fn hidden_greeting_falls_back_to_the_feature_set() {
        let anonymous: &[&str] = &["220 Welcome"];
        let glftpd = [
            " AUTH TLS",
            " PBSZ",
            " PROT",
            " CPSV",
            " SSCN",
            " MDTM",
            " SIZE",
            " REST STREAM",
            " EPRT",
            " EPSV",
            " CEPR",
        ];
        assert_eq!(detect(anonymous, &glftpd), ServerKind::Glftpd);

        let drftpd = [
            " MLST type*,x.crc32*,size*",
            " PRET",
            " CPSV",
            " SSCN",
            " CLNT",
            " AUTH TLS",
            " SITE XDUPE",
        ];
        assert_eq!(detect(anonymous, &drftpd), ServerKind::Drftpd);

        let pureftpd = [
            " UTF8",
            " EPRT",
            " MFMT",
            " MLSD",
            " PRET",
            " AUTH TLS",
            " ESTA",
            " PASV",
            " EPSV",
            " ESTP",
        ];
        assert_eq!(detect(anonymous, &pureftpd), ServerKind::PureFtpd);

        let proftpd = [
            " AUTH TLS",
            " CCC",
            " MFF modify;UNIX.group;UNIX.mode;",
            " MFMT",
            " SSCN",
            " UTF8",
        ];
        assert_eq!(detect(anonymous, &proftpd), ServerKind::ProFtpd);
    }

    #[test]
    fn unrecognisable_servers_are_unknown() {
        assert_eq!(
            detect(&["220 Legacy FTP server ready"], &[]),
            ServerKind::Unknown
        );
        // vsftpd's feature list has nothing of its own.
        let vsftpd = [
            " EPRT",
            " EPSV",
            " MDTM",
            " PASV",
            " PBSZ",
            " PROT",
            " REST STREAM",
            " SIZE",
            " TVFS",
        ];
        assert_eq!(detect(&["220 Welcome"], &vsftpd), ServerKind::Unknown);
        assert_eq!(
            ServerKind::detect(None, None, &Features::default()),
            ServerKind::Unknown
        );
    }

    #[test]
    fn windows_syst_reply() {
        let syst = reply(&["215 Windows_NT"]);
        let kind = ServerKind::detect(
            Some(&reply(&["220 Welcome"])),
            Some(&syst),
            &Features::default(),
        );
        assert_eq!(kind, ServerKind::MicrosoftIis);
    }

    #[test]
    fn lab_verified_behaviour() {
        assert!(ServerKind::Drftpd.requires_pret());
        assert!(!ServerKind::Glftpd.requires_pret());
        assert!(
            !ServerKind::PureFtpd.requires_pret(),
            "Pure-FTPd lists PRET but treats it as a no-op"
        );

        assert!(ServerKind::Glftpd.xdupe_unannounced());
        assert!(ServerKind::Glftpd.prefers_stat_listing());
        assert!(ServerKind::Drftpd.data_host_may_differ());
        assert!(ServerKind::Drftpd.sscn_needs_prot_first());
        assert!(!ServerKind::Glftpd.sscn_reply_reflects_state());
        assert!(ServerKind::ProFtpd.sscn_reply_reflects_state());

        assert!(ServerKind::Glftpd.may_truncate_as_tls_client_sender());
        assert!(!ServerKind::Vsftpd.may_truncate_as_tls_client_sender());

        assert_eq!(
            ServerKind::Glftpd.set_modification_time(),
            SetModificationTime::Unsupported
        );
        assert_eq!(
            ServerKind::ProFtpd.set_modification_time(),
            SetModificationTime::Mfmt
        );
        assert_eq!(
            ServerKind::Vsftpd.set_modification_time(),
            SetModificationTime::MdtmWithTime
        );
        assert_eq!(
            ServerKind::Unknown.set_modification_time(),
            SetModificationTime::AskFeatures
        );

        assert!(ServerKind::Vsftpd.auth_tls_may_be_unannounced());
        assert!(ServerKind::Unknown.auth_tls_may_be_unannounced());
        assert!(!ServerKind::Glftpd.auth_tls_may_be_unannounced());
    }
}
