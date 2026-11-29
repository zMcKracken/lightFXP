// SPDX-License-Identifier: GPL-3.0-or-later

//! Replies captured verbatim from the servers of the test lab (`lab/NOTES.md`,
//! section 5.2), fed through the parsers. They pin the parsers to what real
//! servers send, including the places where servers bend the specifications.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "this whole file is test code; a failure should panic"
)]

use lightfxp_proto::{
    EntryKind, Features, ListLine, Reply, ReplyParser, ServerKind, parse_list_line,
};

fn reply(text: &str) -> Reply {
    let mut parser = ReplyParser::new();
    let mut result = None;
    for line in text.lines() {
        assert!(result.is_none(), "text continues after the reply ended");
        result = parser.push_line(line.as_bytes()).unwrap();
    }
    result.expect("the capture is one complete reply")
}

fn features(text: &str) -> Features {
    Features::from_reply(&reply(text))
}

const GLFTPD: &str = "\
211- Extensions supported:
 AUTH TLS
 AUTH SSL
 PBSZ
 PROT
 CPSV
 SSCN
 MDTM
 SIZE
 REST STREAM
 SYST
 EPRT
 EPSV
 CEPR
211 End";

const DRFTPD: &str = "\
211-Extensions supported:
 MLST type*,x.crc32*,size*,modify*,unix.owner*,unix.group*,x.slaves*,x.xfertime*
 PRET
 CPSV
 SSCN
 NOOP
 CLNT
 AUTH TLS
 PBSZ
 SITE XDUPE
211 End";

const PROFTPD: &str = "\
211-Features:
 AUTH TLS
 CCC
 CLNT
 CSID
 EPRT
 EPSV
 HASH CRC32;MD5;SHA-1*;SHA-256;SHA-512;
 HOST
 LANG en-US*
 MD5
 MDTM
 MFF modify;UNIX.group;UNIX.mode;
 MFMT
 MLST modify*;perm*;size*;type*;unique*;UNIX.group*;UNIX.groupname*;UNIX.mode*;UNIX.owner*;UNIX.ownername*;
 MODE Z
 PBSZ
 PROT
 RANG STREAM
 REST STREAM
 SITE COPY
 SITE MKDIR
 SITE RMDIR
 SITE SYMLINK
 SITE UTIME
 SIZE
 SSCN
 TVFS
 UTF8
 XCRC
 XMD5
 XSHA
 XSHA1
 XSHA256
 XSHA512
211 End";

const PUREFTPD: &str = "\
211-Extensions supported:
 UTF8
 EPRT
 IDLE
 MDTM
 SIZE
 MFMT
 REST STREAM
 MLST type*;size*;sizd*;modify*;UNIX.mode*;UNIX.uid*;UNIX.gid*;unique*;
 MLSD
 PRET
 AUTH TLS
 PBSZ
 PROT
 TVFS
 ESTA
 PASV
 EPSV
 ESTP
211 End.";

const VSFTPD: &str = "\
211-Features:
 EPRT
 EPSV
 MDTM
 PASV
 PBSZ
 PROT
 REST STREAM
 SIZE
 TVFS
211 End";

#[test]
fn glftpd_features() {
    let f = features(GLFTPD);
    assert!(f.auth_tls() && f.auth_ssl());
    assert!(f.sscn() && f.cpsv());
    assert!(f.rest_stream() && f.mdtm() && f.size());
    assert!(f.epsv() && f.eprt());
    // Supported by the server but not announced, or simply absent:
    assert!(
        !f.xdupe()
            && !f.pret()
            && !f.mlsd()
            && !f.mfmt()
            && !f.utf8()
            && !f.mode_z()
            && !f.ccc()
            && !f.clnt()
    );
    assert_eq!(ServerKind::detect(None, None, &f), ServerKind::Glftpd);
}

#[test]
fn drftpd_features_with_comma_separated_facts() {
    let f = features(DRFTPD);
    assert!(f.pret() && f.cpsv() && f.sscn() && f.xdupe() && f.clnt() && f.auth_tls());
    assert!(!f.epsv() && !f.eprt() && !f.rest_stream());
    let facts: Vec<String> = f.mlst_facts().into_iter().map(|fact| fact.name).collect();
    assert_eq!(
        facts,
        [
            "type",
            "x.crc32",
            "size",
            "modify",
            "unix.owner",
            "unix.group",
            "x.slaves",
            "x.xfertime"
        ]
    );
    assert!(f.mlst_facts().iter().all(|fact| fact.enabled));
    assert_eq!(ServerKind::detect(None, None, &f), ServerKind::Drftpd);
}

#[test]
fn proftpd_features() {
    let f = features(PROFTPD);
    assert!(
        f.auth_tls()
            && f.ccc()
            && f.clnt()
            && f.mfmt()
            && f.mlsd()
            && f.mode_z()
            && f.sscn()
            && f.utf8()
    );
    assert!(!f.cpsv() && !f.pret() && !f.xdupe());
    // Five `SITE ...` lines merge into one entry.
    assert!(f.has_parameter("SITE", "UTIME") && f.has_parameter("SITE", "COPY"));
    assert!(f.has_parameter("HASH", "SHA-256"));
    let facts = f.mlst_facts();
    assert_eq!(facts.len(), 10);
    assert!(
        facts
            .iter()
            .any(|fact| fact.name == "unix.mode" && fact.enabled)
    );
    assert_eq!(ServerKind::detect(None, None, &f), ServerKind::ProFtpd);
}

#[test]
fn pureftpd_features_with_a_dotted_terminator() {
    let f = features(PUREFTPD);
    assert!(f.utf8() && f.mfmt() && f.mlsd() && f.pret() && f.auth_tls() && f.rest_stream());
    assert!(!f.sscn() && !f.cpsv());
    assert_eq!(f.mlst_facts().len(), 8);
    assert_eq!(ServerKind::detect(None, None, &f), ServerKind::PureFtpd);
}

#[test]
fn vsftpd_does_not_announce_tls_or_utf8() {
    let f = features(VSFTPD);
    assert!(!f.auth_tls(), "vsftpd supports AUTH TLS without listing it");
    assert!(!f.utf8() && !f.mlsd() && !f.sscn() && !f.cpsv() && !f.pret());
    assert!(f.epsv() && f.rest_stream() && f.mdtm() && f.size());
    assert!(f.has("PROT") && f.has("PBSZ"));
    assert_eq!(ServerKind::detect(None, None, &f), ServerKind::Unknown);
}

#[test]
fn feat_denied_by_the_legacy_server() {
    assert!(features("550 FEAT: Operation not permitted").is_empty());
}

#[test]
fn stat_listing_from_glftpd() {
    let reply = reply(
        "213- status of -la /:\n\
         total 10\n\
         drwxrwxrwx   1 glftpd   glftpd         22 Nov 29 18:28 .\n\
         drwxr-xr-x   1 glftpd   glftpd         52 Nov 29 18:28 ..\n\
         -rw-r--r--   1 tester   NoGroup      4096 Nov 29 18:28 p036550.bin\n\
         213 End of Status",
    );
    assert_eq!(reply.code(), 213);
    let parsed: Vec<ListLine> = reply
        .body_lines()
        .iter()
        .map(|line| parse_list_line(line))
        .collect();
    assert_eq!(parsed.first(), Some(&ListLine::Ignored), "the `total` line");
    let entries: Vec<_> = parsed
        .into_iter()
        .filter_map(|line| match line {
            ListLine::Entry(entry) => Some(entry),
            ListLine::Ignored | ListLine::Unrecognised => None,
        })
        .collect();
    assert_eq!(entries.len(), 3);
    assert!(
        entries
            .iter()
            .take(2)
            .all(lightfxp_proto::Entry::is_dot_entry)
    );
    let file = entries.last().unwrap();
    assert_eq!(
        (file.name.as_slice(), file.kind, file.size),
        (&b"p036550.bin"[..], EntryKind::File, Some(4096))
    );
}

#[test]
fn stat_listing_from_proftpd_uses_212_and_indented_lines() {
    let reply = reply(
        "212-Status of .:\n \
         drwxr-xr-x   1 tester   1000           70 Nov 29 18:53 .\n \
         drwxr-xr-x   1 tester   1000           70 Nov 29 18:53 ..\n \
         -rw-r--r--   1 tester   1000         4096 Nov 29 18:53 p633970.bin\n\
         212 End of status",
    );
    assert_eq!(reply.code(), 212);
    let files: Vec<_> = reply
        .body_lines()
        .iter()
        .filter_map(|line| match parse_list_line(line) {
            ListLine::Entry(entry) if !entry.is_dot_entry() => Some(entry),
            _ => None,
        })
        .collect();
    assert_eq!(files.len(), 1);
    assert_eq!(files.first().unwrap().name, b"p633970.bin");
}

#[test]
fn glftpd_transfer_completion_block() {
    // The second line starts with `226 ` followed by another space.
    let reply = reply(
        "226- [Ul: 0.3MiB] [Dl: 0.3MiB] [Speed: 547398.00KiB/s] [Free: 128463MB]\n\
         226  [Section: DEFAULT] [Credits: 14.6MiB] [Ratio: UL&DL: Unlimited]",
    );
    assert_eq!(reply.code(), 226);
    assert_eq!(reply.lines().len(), 2);
    assert_eq!(
        reply.last_line(),
        b" [Section: DEFAULT] [Credits: 14.6MiB] [Ratio: UL&DL: Unlimited]"
    );
}

#[test]
fn glftpd_refusals_that_deserve_a_clear_message() {
    for text in [
        "500 Illegal PORT command: private network address disallowed.",
        "425 Transfers to private network addresses are disallowed.",
        "435 Failed TLS negotiation on data channel (timeout), disconnected",
        "530 Sorry, your account is restricted to 2 simultaneous logins.",
        "553 File is being uploaded by tester",
    ] {
        assert!(reply(text).is_negative(), "{text}");
    }
}
