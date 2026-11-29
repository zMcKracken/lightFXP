// SPDX-License-Identifier: GPL-3.0-or-later

//! View models: the state the interface draws.
//!
//! These types hold what is shown, not how it was obtained. The engine fills
//! them through events; the demo mode fills them with canned data.

use std::collections::BTreeSet;

/// What a row in a file pane is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// A symbolic link.
    Link,
}

/// One row of a file pane.
#[derive(Debug, Clone)]
pub struct FileRow {
    /// Display name.
    pub name: String,
    /// The name as the server or the file system gave it, for requests.
    pub raw_name: Vec<u8>,
    /// Folder, file or link.
    pub kind: FileKind,
    /// Size in bytes, absent for folders.
    pub size: Option<u64>,
    /// Modification time, already formatted.
    pub modified: String,
    /// Permission string, empty where the protocol has none.
    pub permissions: String,
    /// Owner and group, empty where the protocol has none.
    pub owner: String,
}

/// How a pane's connection is protected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Security {
    /// The local file system: nothing to protect.
    Local,
    /// Not connected.
    Offline,
    /// Connected without encryption.
    Plain,
    /// Connected with encryption; the string names the protocol, e.g. `TLS 1.3`.
    Encrypted(String),
}

/// One of the two file panes.
#[derive(Debug, Clone)]
pub struct Pane {
    /// Site name, or empty for the local pane.
    pub title: String,
    /// Protection of the connection.
    pub security: Security,
    /// Current directory.
    pub path: String,
    /// Directory contents.
    pub rows: Vec<FileRow>,
    /// Indexes of the selected rows.
    pub selected: BTreeSet<usize>,
}

impl Pane {
    /// Number of folders, number of files, and total size of the files.
    #[must_use]
    pub fn totals(&self) -> (usize, usize, u64) {
        self.rows
            .iter()
            .fold((0, 0, 0), |(folders, files, bytes), row| match row.kind {
                FileKind::Folder => (folders + 1, files, bytes),
                FileKind::File | FileKind::Link => {
                    (folders, files + 1, bytes + row.size.unwrap_or(0))
                }
            })
    }
}

/// What a queue item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueKind {
    /// Remote to local.
    Download,
    /// Local to remote.
    Upload,
    /// Remote to remote.
    SiteToSite,
    /// Local to local.
    Copy,
}

/// Where a queue item stands.
#[derive(Debug, Clone, PartialEq)]
pub enum QueueState {
    /// Not started.
    Pending,
    /// In progress, with the fraction done (0.0..=1.0) and the speed in bytes per second.
    Active {
        /// Fraction completed.
        progress: f32,
        /// Current speed.
        bytes_per_second: u64,
    },
    /// Finished.
    Done,
    /// Failed, with the reason.
    Failed(String),
}

/// One entry of the transfer queue.
#[derive(Debug, Clone)]
pub struct QueueItem {
    /// The engine's identifier for the transfer.
    pub id: u64,
    /// File or folder name.
    pub name: String,
    /// Direction of the transfer.
    pub kind: QueueKind,
    /// Where it comes from.
    pub source: String,
    /// Where it goes.
    pub target: String,
    /// Size in bytes when known.
    pub size: Option<u64>,
    /// Progress.
    pub state: QueueState,
}

/// Which connection a log line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogSide {
    /// The left pane's connection.
    Left,
    /// The right pane's connection.
    Right,
    /// The application itself.
    App,
}

/// What a log line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    /// A command sent to a server.
    Command,
    /// A server reply.
    Reply,
    /// An error.
    Error,
    /// A note from the application.
    Info,
}

/// One line of the status log.
#[derive(Debug, Clone)]
pub struct LogLine {
    /// Connection the line belongs to.
    pub side: LogSide,
    /// Kind of line.
    pub kind: LogKind,
    /// The text.
    pub text: String,
}

/// Transfer type selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferMode {
    /// ASCII for names matching the ASCII filter, binary otherwise.
    Auto,
    /// Always `TYPE I`.
    Binary,
    /// Always `TYPE A`.
    Ascii,
}

/// How a site is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionType {
    /// FTP without encryption.
    Ftp,
    /// FTP upgraded with `AUTH TLS`.
    FtpExplicitTls,
    /// FTP inside TLS from the first byte.
    FtpImplicitTls,
    /// SFTP over SSH.
    Sftp,
}

/// How a site authenticates the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginType {
    /// User name and stored password.
    Normal,
    /// Anonymous FTP.
    Anonymous,
    /// Ask for the password at connect time.
    Prompt,
    /// SSH key or TLS client certificate.
    Key,
}

/// Which command lists directories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListCommand {
    /// Pick from what the server supports.
    Auto,
    /// `LIST` over a data connection.
    List,
    /// `MLSD` over a data connection.
    Mlsd,
    /// `STAT -l` over the control connection.
    StatL,
}

/// Data connection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataMode {
    /// Whatever the global preference says.
    Global,
    /// The client connects to the server.
    Passive,
    /// The server connects to the client.
    Active,
}

/// How transfers between two sites are carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteToSiteMethod {
    /// The two servers exchange data directly.
    Direct,
    /// The data passes through this computer.
    Indirect,
}

/// The settings of one site, as edited in the Site Manager.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent per-site switch"
)]
#[derive(Debug, Clone)]
pub struct SiteProfile {
    /// Display name.
    pub name: String,
    /// Group the site belongs to.
    pub group: String,
    /// Protocol.
    pub connection: ConnectionType,
    /// Host name or address.
    pub address: String,
    /// Port, as typed.
    pub port: String,
    /// Authentication method.
    pub login: LoginType,
    /// User name.
    pub user: String,
    /// Password. Lives in the vault in the real application; here only while editing.
    pub password: String,
    /// Directory entered after login.
    pub remote_path: String,
    /// Local directory shown alongside.
    pub local_path: String,
    /// Free-form notes.
    pub notes: String,
    /// Listing command.
    pub list_command: ListCommand,
    /// Data connection mode.
    pub data_mode: DataMode,
    /// Encrypt directory listings.
    pub secure_listing: bool,
    /// Encrypt file transfers.
    pub secure_transfers: bool,
    /// Encrypt transfers between two sites.
    pub secure_site_to_site: bool,
    /// Direct or indirect transfers between sites.
    pub site_to_site: SiteToSiteMethod,
    /// As transfer source, take the active role.
    pub fxp_source_active: bool,
    /// As transfer target, take the passive role.
    pub fxp_target_passive: bool,
    /// The site needs legacy encryption.
    pub legacy_tls: bool,
}
