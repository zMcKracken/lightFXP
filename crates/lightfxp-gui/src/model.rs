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
    /// A deletion, a rename or a command.
    Action,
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
    /// Left alone, with the reason.
    Skipped(String),
    /// Failed, with the reason.
    Failed(String),
}

impl QueueState {
    /// Whether the item is still in the engine's queue: finished and
    /// skipped items are only kept on screen.
    #[must_use]
    pub const fn is_live(&self) -> bool {
        !matches!(self, Self::Done | Self::Skipped(_))
    }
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
    /// Whether it is a folder still to be opened into its contents.
    pub folder: bool,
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
