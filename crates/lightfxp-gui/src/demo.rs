// SPDX-License-Identifier: GPL-3.0-or-later

//! Canned data for `--demo` and for interface tests.
//!
//! Host names and addresses are from the ranges reserved for documentation
//! (RFC 2606, RFC 5737): nothing here refers to a real server.

use std::collections::BTreeSet;

use lightfxp_config::choices::{
    ConnectionType, ListCommand, LoginType, SiteToSiteMethod, TlsFloor,
};
use lightfxp_config::{SiteEntry, SiteOverrides};

use crate::model::{
    FileKind, FileRow, LogKind, LogLine, LogSide, Pane, QueueItem, QueueKind, QueueState, Security,
};
use crate::profile::Profile;

const MIB: u64 = 1024 * 1024;

fn folder(name: &str, modified: &str) -> FileRow {
    FileRow {
        name: name.to_owned(),
        raw_name: name.as_bytes().to_vec(),
        kind: FileKind::Folder,
        size: None,
        modified: modified.to_owned(),
        permissions: "drwxrwxrwx".to_owned(),
        owner: "tester NoGroup".to_owned(),
    }
}

fn file(name: &str, size: u64, modified: &str) -> FileRow {
    FileRow {
        name: name.to_owned(),
        raw_name: name.as_bytes().to_vec(),
        kind: FileKind::File,
        size: Some(size),
        modified: modified.to_owned(),
        permissions: "-rw-r--r--".to_owned(),
        owner: "tester NoGroup".to_owned(),
    }
}

fn archive_parts(prefix: &str, count: u32, modified: &str) -> Vec<FileRow> {
    let mut rows = vec![file(&format!("{prefix}.rar"), 90 * MIB, modified)];
    rows.extend((0..count).map(|part| file(&format!("{prefix}.r{part:02}"), 90 * MIB, modified)));
    rows
}

/// The left pane: a release directory on the first lab server.
#[must_use]
pub fn left_pane() -> Pane {
    let mut rows = vec![
        folder("Sample", "2026-11-29 18:20"),
        folder("Proof", "2026-11-29 18:20"),
    ];
    rows.push(file("demo.project-lfxp.nfo", 4096, "2026-11-29 18:21"));
    rows.push(file("demo.project-lfxp.sfv", 1280, "2026-11-29 18:21"));
    rows.extend(archive_parts("demo.project-lfxp", 9, "2026-11-29 18:28"));
    let mut pane = Pane {
        title: "glftpd-one".to_owned(),
        security: Security::Encrypted("TLS 1.3".to_owned()),
        path: "/site/incoming/Demo.Project.2026-LFXP".to_owned(),
        rows,
        selected: BTreeSet::from([5, 6, 7]),
        show_hidden: true,
        tree: crate::tree::FolderTree::default(),
        sort: crate::model::PaneSort::default(),
    };
    pane.learn_folders(true);
    pane
}

/// The right pane: the same directory, half transferred, on the second lab server.
#[must_use]
pub fn right_pane() -> Pane {
    let mut rows = vec![folder("Sample", "2026-11-29 18:31")];
    rows.push(file("demo.project-lfxp.nfo", 4096, "2026-11-29 18:31"));
    rows.push(file("demo.project-lfxp.sfv", 1280, "2026-11-29 18:31"));
    rows.extend(archive_parts("demo.project-lfxp", 3, "2026-11-29 18:33"));
    let mut pane = Pane {
        title: "glftpd-two".to_owned(),
        security: Security::Encrypted("TLS 1.3".to_owned()),
        path: "/site/incoming/Demo.Project.2026-LFXP".to_owned(),
        rows,
        selected: BTreeSet::new(),
        show_hidden: true,
        tree: crate::tree::FolderTree::default(),
        sort: crate::model::PaneSort::default(),
    };
    pane.learn_folders(true);
    pane
}

/// A queue in the middle of a site-to-site transfer.
#[must_use]
pub fn queue() -> Vec<QueueItem> {
    let item = |part: u32, state: QueueState| QueueItem {
        id: 0,
        name: format!("demo.project-lfxp.r{part:02}"),
        kind: QueueKind::SiteToSite,
        folder: false,
        source: "glftpd-one".to_owned(),
        target: "glftpd-two".to_owned(),
        size: Some(90 * MIB),
        state,
    };
    let mut items = vec![
        item(2, QueueState::Done),
        item(
            3,
            QueueState::Active {
                progress: 0.62,
                existing: 0.0,
                bytes_per_second: 11_534_336,
            },
        ),
        item(4, QueueState::Pending),
        item(5, QueueState::Pending),
        item(
            6,
            QueueState::Failed("553 X-DUPE: already on the server".to_owned()),
        ),
        item(7, QueueState::Pending),
        item(8, QueueState::Pending),
    ];
    items.push(QueueItem {
        id: 0,
        name: "Proof".to_owned(),
        kind: QueueKind::SiteToSite,
        folder: false,
        source: "glftpd-one".to_owned(),
        target: "glftpd-two".to_owned(),
        size: None,
        state: QueueState::Pending,
    });
    items.push(QueueItem {
        id: 0,
        name: "demo.project-lfxp.nfo".to_owned(),
        kind: QueueKind::Download,
        folder: false,
        source: "glftpd-one".to_owned(),
        target: "~/Downloads".to_owned(),
        size: Some(4096),
        state: QueueState::Pending,
    });
    items
}

/// The control-channel dialogue of a TLS-protected site-to-site transfer.
#[must_use]
pub fn log() -> Vec<LogLine> {
    use LogKind::{Command, Error, Info, Reply};
    use LogSide::{App, Left, Right};
    [
        (App, Info, "Site to site: glftpd-one to glftpd-two, demo.project-lfxp.r03"),
        (Left, Command, "TYPE I"),
        (Left, Reply, "200 Type set to I."),
        (Right, Command, "TYPE I"),
        (Right, Reply, "200 Type set to I."),
        (Left, Command, "PROT P"),
        (Left, Reply, "200 Protection set to Private"),
        (Right, Command, "PROT P"),
        (Right, Reply, "200 Protection set to Private"),
        (Right, Command, "SSCN ON"),
        (Right, Reply, "200 SSCN:CLIENT METHOD"),
        (Left, Command, "PASV"),
        (Left, Reply, "227 Entering Passive Mode (192,0,2,11,195,88)"),
        (Right, Command, "PORT 192,0,2,11,195,88"),
        (Right, Reply, "200 PORT command successful."),
        (Right, Command, "STOR demo.project-lfxp.r03"),
        (Right, Reply, "150 Opening BINARY mode data connection for demo.project-lfxp.r03 using SSL/TLS."),
        (Left, Command, "RETR demo.project-lfxp.r03"),
        (Left, Reply, "150 Opening BINARY mode data connection for demo.project-lfxp.r03 (94371840 bytes) using SSL/TLS."),
        (Right, Error, "553 X-DUPE: demo.project-lfxp.r06"),
        (App, Info, "demo.project-lfxp.r06 is already on glftpd-two: removed from the queue"),
    ]
    .into_iter()
    .map(|(side, kind, text)| LogLine {
        side,
        kind,
        text: text.to_owned(),
        time: String::new(),
    })
    .collect()
}

/// A profile with a handful of sites in two groups, kept only in memory.
#[must_use]
pub fn profile() -> Profile {
    let glftpd = |name: &str, address: &str| SiteEntry {
        // Fixed identifiers keep the demonstration the same on every run.
        id: format!("demo-{name}"),
        group: vec!["Lab".to_owned()],
        connection: ConnectionType::FtpExplicitTls,
        addresses: vec![address.to_owned()],
        port: 2121,
        login: LoginType::Normal,
        user: "tester".to_owned(),
        remote_path: "/site/incoming".to_owned(),
        local_path: "~/Downloads".to_owned(),
        options: SiteOverrides {
            list_command: Some(ListCommand::StatL),
            ..SiteOverrides::default()
        },
        ..SiteEntry::named(name)
    };
    let mut legacy = glftpd("old-archive", "legacy.example.net");
    legacy.group = vec!["Archive".to_owned()];
    legacy.port = 21;
    legacy.options = SiteOverrides {
        list_command: Some(ListCommand::List),
        secure_site_to_site: Some(false),
        tls_minimum_version: Some(TlsFloor::Tls10),
        ..SiteOverrides::default()
    };
    legacy.notes = String::from("TLS 1.0 only.");

    let mut sftp = glftpd("backup-sftp", "backup.example.org");
    sftp.group = vec!["Archive".to_owned()];
    sftp.connection = ConnectionType::Sftp;
    sftp.port = 22;
    sftp.login = LoginType::Key;
    sftp.options = SiteOverrides {
        site_to_site_method: Some(SiteToSiteMethod::Indirect),
        ..SiteOverrides::default()
    };

    let mut profile = Profile::in_memory();
    for site in [
        glftpd("glftpd-one", "one.lab.example"),
        glftpd("glftpd-two", "two.lab.example"),
        glftpd("proftpd", "pro.lab.example"),
        legacy,
        sftp,
    ] {
        // The names are distinct, so adding cannot fail.
        let _ = profile.book.add_site(site);
    }
    profile
}
