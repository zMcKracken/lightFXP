// SPDX-License-Identifier: GPL-3.0-or-later

//! View models: the state the interface draws.
//!
//! These types hold what is shown, not how it was obtained. The engine fills
//! them through events; the demo mode fills them with canned data.

use std::collections::BTreeSet;

use lightfxp_config::choices::SortColumn;

/// What a row in a file pane is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FileKind {
    /// A folder.
    Folder,
    /// A regular file.
    #[default]
    File,
    /// A symbolic link.
    Link,
}

/// One row of a file pane.
#[derive(Debug, Clone, Default)]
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
    /// Whether hidden files are shown here, for the mark in the menu.
    pub show_hidden: bool,
    /// FlashFXP "Folder Tree": what is known of the folders here.
    pub tree: crate::tree::FolderTree,
    /// The column the list is ordered by.
    pub sort: PaneSort,
}

/// How the list of a pane is ordered: as the preferences say, until the
/// heading of a column is clicked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaneSort {
    /// The column whose heading was clicked, and whether the list runs
    /// from last to first.
    pub chosen: Option<(SortColumn, bool)>,
    /// What the preferences said when the list was last ordered.
    pub default: (SortColumn, bool),
}

impl PaneSort {
    /// The column the list is ordered by, and whether from last to first.
    #[must_use]
    pub fn shown(self) -> (SortColumn, bool) {
        self.chosen.unwrap_or(self.default)
    }

    /// A click on the heading of a column: the list is ordered by it; on
    /// the column it is ordered by already, the other way round.
    pub fn clicked(&mut self, column: SortColumn) {
        let (now, descending) = self.shown();
        self.chosen = Some((column, now == column && !descending));
    }

    /// What the preferences say now. A default that changed replaces what
    /// was clicked: whoever changes it wants to see it.
    pub fn follow(&mut self, default: (SortColumn, bool)) {
        if default != self.default {
            self.default = default;
            self.chosen = None;
        }
    }
}

impl Pane {
    /// How many entries are selected, and the total of their sizes. A
    /// folder's size is what the listing says of the folder itself, not
    /// of what is in it: it counts only with FlashFXP's `CDiT` setting.
    #[must_use]
    pub fn selection_total(&self, with_folders: bool) -> (usize, u64) {
        let chosen = self
            .selected
            .iter()
            .filter_map(|index| self.rows.get(*index));
        chosen.fold((0, 0u64), |(count, bytes), row| {
            let size = match row.kind {
                FileKind::Folder if !with_folders => 0,
                _ => row.size.unwrap_or(0),
            };
            (count + 1, bytes.saturating_add(size))
        })
    }

    /// How paths are written here: a site's way, or this computer's.
    #[must_use]
    pub fn paths(&self) -> crate::tree::Paths {
        if self.security == Security::Local {
            crate::tree::Paths::Computer
        } else {
            crate::tree::Paths::Site
        }
    }

    /// Tells the folder tree what the list shows now. With `expand`,
    /// FlashFXP's "Auto expand folders", the folder shown is opened in it.
    pub fn learn_folders(&mut self, expand: bool) {
        let folders = self
            .rows
            .iter()
            .filter(|row| row.kind == FileKind::Folder)
            .map(|row| row.name.clone())
            .collect();
        self.tree.visited(self.paths(), &self.path, folders, expand);
    }

    /// Orders the list again. What was selected stays selected, wherever
    /// it ends up.
    pub fn resort(&mut self, sorting: Sorting) {
        let selected: Vec<Vec<u8>> = self
            .selected
            .iter()
            .filter_map(|index| self.rows.get(*index))
            .map(|row| row.raw_name.clone())
            .collect();
        sort_rows(&mut self.rows, sorting);
        self.selected = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| selected.contains(&row.raw_name))
            .map(|(index, _)| index)
            .collect();
    }

    /// Whether there is a folder above the one shown: what the `..` row
    /// at the top of the list leads to.
    #[must_use]
    pub fn has_parent(&self) -> bool {
        match self.security {
            Security::Offline => false,
            Security::Local => std::path::Path::new(&self.path).parent().is_some(),
            Security::Plain | Security::Encrypted(_) => !self.path.is_empty() && self.path != "/",
        }
    }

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
        /// The part of that fraction that was there before this transfer
        /// began: more than none when a file is being resumed.
        existing: f32,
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
    /// When it was logged, as `HH:MM:SS` on this computer's clock. Empty
    /// for canned lines.
    pub time: String,
}

/// What the status window shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LogView {
    /// The session: everything said to and by the sites.
    #[default]
    Session,
    /// FlashFXP's "Error/Transfer Status": what went wrong, and what was
    /// said about the queue and the transfers.
    Transfers,
}

impl LogView {
    /// Whether a line belongs in this view.
    #[must_use]
    pub fn shows(self, line: &LogLine) -> bool {
        match self {
            Self::Session => true,
            Self::Transfers => line.kind == LogKind::Error || line.side == LogSide::App,
        }
    }
}

/// FlashFXP "Pop up window for login messages": what a site said when it
/// let us in, from the log of the connection that was just made. The
/// lines of the `230` reply but the last, which only says the login worked.
/// `None` when the site said nothing more than that.
#[must_use]
pub fn login_banner(log: &[LogLine], side: LogSide) -> Option<String> {
    // Back to where this connection began.
    let since = log
        .iter()
        .rposition(|line| line.side == side && line.text.starts_with("Connecting to"))
        .unwrap_or(0);
    let lines: Vec<&str> = log
        .get(since..)
        .unwrap_or_default()
        .iter()
        .filter(|line| line.side == side && line.kind == LogKind::Reply)
        .filter_map(|line| line.text.strip_prefix("230-"))
        .map(|text| text.strip_prefix(' ').unwrap_or(text))
        .collect();
    let said = lines.join("\n");
    (!said.trim().is_empty()).then_some(said)
}

/// How a file list is ordered: FlashFXP's "File List Default Sort" and the
/// grouping options of the file browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sorting {
    /// The column.
    pub column: SortColumn,
    /// Largest, latest, last first.
    pub descending: bool,
    /// "Group folders on top".
    pub folders_first: bool,
    /// "Group symbolic link folders under regular folder": links come
    /// after the folders and before the files.
    pub links_after_folders: bool,
}

impl Default for Sorting {
    fn default() -> Self {
        Self {
            column: SortColumn::Name,
            descending: false,
            folders_first: true,
            links_after_folders: false,
        }
    }
}

/// Orders the rows of a file list. Rows that are equal in the column
/// chosen are ordered by name, so the order never depends on how the
/// listing happened to arrive.
pub fn sort_rows(rows: &mut [FileRow], sorting: Sorting) {
    /// What a row is ordered by in the column chosen.
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    enum Key {
        Nothing,
        Number(Option<u64>),
        Text(String),
    }
    let extension = |row: &FileRow| {
        row.name
            .rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty())
            .map_or_else(String::new, |(_, extension)| extension.to_lowercase())
    };
    // Owner and group are shown as one text: "owner group".
    let owner_and_group = |row: &FileRow| {
        let mut parts = row.owner.splitn(2, ' ');
        let owner = parts.next().unwrap_or_default().to_lowercase();
        let group = parts.next().unwrap_or_default().to_lowercase();
        (owner, group)
    };
    // Worked out once per row, not once per comparison: a folder can hold
    // a hundred thousand entries.
    let mut keyed: Vec<(u8, Key, String, FileRow)> = rows
        .iter_mut()
        .map(|row| {
            let rank = match row.kind {
                FileKind::Folder if sorting.folders_first => 0,
                FileKind::Link if sorting.folders_first && sorting.links_after_folders => 1,
                _ => 2,
            };
            let key = match sorting.column {
                SortColumn::Name => Key::Nothing,
                SortColumn::Size => Key::Number(row.size),
                SortColumn::Extension => Key::Text(extension(row)),
                SortColumn::Date => Key::Text(row.modified.clone()),
                SortColumn::Owner => Key::Text(owner_and_group(row).0),
                SortColumn::Group => Key::Text(owner_and_group(row).1),
                SortColumn::Attributes => Key::Text(row.permissions.clone()),
            };
            (rank, key, row.name.to_lowercase(), std::mem::take(row))
        })
        .collect();
    keyed.sort_by(|a, b| {
        let ordered = a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2));
        // Folders stay on top whichever way the rest is turned.
        a.0.cmp(&b.0).then(if sorting.descending {
            ordered.reverse()
        } else {
            ordered
        })
    });
    for (slot, (_, _, _, row)) in rows.iter_mut().zip(keyed) {
        *slot = row;
    }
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

/// FlashFXP "Compare Folders": the rows of each list that the other list
/// does not have as they are. A file is the same when its name and size
/// are; a folder when its name is. Names are compared without regard to
/// case, as servers and Windows disks differ about it.
#[must_use]
pub fn differences(left: &[FileRow], right: &[FileRow]) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let missing_from = |rows: &[FileRow], other: &[FileRow]| {
        rows.iter()
            .enumerate()
            .filter(|(_, row)| {
                !other.iter().any(|candidate| {
                    candidate.name.to_lowercase() == row.name.to_lowercase()
                        && (candidate.kind == FileKind::Folder) == (row.kind == FileKind::Folder)
                        && (row.kind == FileKind::Folder || candidate.size == row.size)
                })
            })
            .map(|(index, _)| index)
            .collect()
    };
    (missing_from(left, right), missing_from(right, left))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, kind: FileKind, size: u64, modified: &str, owner: &str) -> FileRow {
        FileRow {
            name: name.to_owned(),
            raw_name: name.as_bytes().to_vec(),
            kind,
            size: (kind != FileKind::Folder).then_some(size),
            modified: modified.to_owned(),
            permissions: String::new(),
            owner: owner.to_owned(),
        }
    }

    fn listing() -> Vec<FileRow> {
        vec![
            row(
                "beta.nfo",
                FileKind::File,
                300,
                "2026-01-03 10:00",
                "zed staff",
            ),
            row(
                "Alpha.rar",
                FileKind::File,
                900,
                "2026-01-01 10:00",
                "amy wheel",
            ),
            row("zeta", FileKind::Folder, 0, "2026-01-02 10:00", "bob staff"),
            row("link", FileKind::Link, 5, "2026-01-05 10:00", "bob staff"),
            row("Docs", FileKind::Folder, 0, "2026-01-04 10:00", "amy wheel"),
            row(
                "gamma.RAR",
                FileKind::File,
                100,
                "2026-01-02 10:00",
                "bob admin",
            ),
            row(
                ".hidden",
                FileKind::File,
                50,
                "2026-01-06 10:00",
                "amy admin",
            ),
        ]
    }

    fn sorted(sorting: Sorting) -> Vec<String> {
        let mut rows = listing();
        sort_rows(&mut rows, sorting);
        rows.into_iter().map(|row| row.name).collect()
    }

    #[test]
    #[expect(clippy::too_many_lines, reason = "one expected order per column")]
    fn every_column_both_ways() {
        let by = |column, descending| {
            sorted(Sorting {
                column,
                descending,
                ..Sorting::default()
            })
        };
        // Folders first, then the rest; names without regard to case.
        assert_eq!(
            by(SortColumn::Name, false),
            [
                "Docs",
                "zeta",
                ".hidden",
                "Alpha.rar",
                "beta.nfo",
                "gamma.RAR",
                "link"
            ]
        );
        // Turned round, the folders are still on top.
        assert_eq!(
            by(SortColumn::Name, true),
            [
                "zeta",
                "Docs",
                "link",
                "gamma.RAR",
                "beta.nfo",
                "Alpha.rar",
                ".hidden"
            ]
        );
        assert_eq!(
            by(SortColumn::Size, false),
            [
                "Docs",
                "zeta",
                "link",
                ".hidden",
                "gamma.RAR",
                "beta.nfo",
                "Alpha.rar"
            ]
        );
        assert_eq!(
            by(SortColumn::Size, true),
            [
                "zeta",
                "Docs",
                "Alpha.rar",
                "beta.nfo",
                "gamma.RAR",
                ".hidden",
                "link"
            ]
        );
        // A name that is all extension has none; `rar` and `RAR` are one.
        assert_eq!(
            by(SortColumn::Extension, false),
            [
                "Docs",
                "zeta",
                ".hidden",
                "link",
                "beta.nfo",
                "Alpha.rar",
                "gamma.RAR"
            ]
        );
        assert_eq!(
            by(SortColumn::Date, false),
            [
                "zeta",
                "Docs",
                "Alpha.rar",
                "gamma.RAR",
                "beta.nfo",
                "link",
                ".hidden"
            ]
        );
        assert_eq!(
            by(SortColumn::Owner, false),
            [
                "Docs",
                "zeta",
                ".hidden",
                "Alpha.rar",
                "gamma.RAR",
                "link",
                "beta.nfo"
            ]
        );
        assert_eq!(
            by(SortColumn::Group, false),
            [
                "zeta",
                "Docs",
                ".hidden",
                "gamma.RAR",
                "beta.nfo",
                "link",
                "Alpha.rar"
            ]
        );
        // Nothing to tell the rows apart by: the names decide.
        assert_eq!(
            by(SortColumn::Attributes, false),
            by(SortColumn::Name, false)
        );
    }

    #[test]
    fn comparing_two_folders_marks_what_each_has_that_the_other_has_not() {
        let left = vec![
            row("same.bin", FileKind::File, 10, "", ""),
            row("Case.BIN", FileKind::File, 20, "", ""),
            row("shorter.bin", FileKind::File, 5, "", ""),
            row("only-here.bin", FileKind::File, 1, "", ""),
            row("folder", FileKind::Folder, 0, "", ""),
            row("thing", FileKind::Folder, 0, "", ""),
        ];
        let right = vec![
            row("folder", FileKind::Folder, 0, "2026-01-01", "someone"),
            row("case.bin", FileKind::File, 20, "", ""),
            row("same.bin", FileKind::File, 10, "another date", ""),
            row("shorter.bin", FileKind::File, 9, "", ""),
            row("thing", FileKind::File, 3, "", ""),
            row("only-there", FileKind::Folder, 0, "", ""),
        ];
        let (in_left, in_right) = differences(&left, &right);
        // A different size, a file that is missing, a folder where the
        // other side has a file of that name.
        assert_eq!(in_left, BTreeSet::from([2, 3, 5]));
        assert_eq!(in_right, BTreeSet::from([3, 4, 5]));
        // Two lists that are the same have nothing to mark.
        let (a, b) = differences(&left, &left);
        assert!(a.is_empty() && b.is_empty());
        let (a, b) = differences(&left, &[]);
        assert_eq!((a.len(), b.len()), (left.len(), 0));
    }

    #[test]
    fn grouping_of_folders_and_links() {
        let mixed = sorted(Sorting {
            folders_first: false,
            ..Sorting::default()
        });
        assert_eq!(
            mixed,
            [
                ".hidden",
                "Alpha.rar",
                "beta.nfo",
                "Docs",
                "gamma.RAR",
                "link",
                "zeta"
            ]
        );
        let links_grouped = sorted(Sorting {
            links_after_folders: true,
            ..Sorting::default()
        });
        assert_eq!(
            links_grouped,
            [
                "Docs",
                "zeta",
                "link",
                ".hidden",
                "Alpha.rar",
                "beta.nfo",
                "gamma.RAR"
            ]
        );
        // Without "folders on top" the links are not set apart either.
        let neither = sorted(Sorting {
            folders_first: false,
            links_after_folders: true,
            ..Sorting::default()
        });
        assert_eq!(neither, mixed);
    }

    #[test]
    fn the_welcome_of_a_site_is_what_its_login_reply_said_before_the_last_line() {
        let line = |side, kind, text: &str| LogLine {
            side,
            kind,
            text: text.to_owned(),
            time: String::new(),
        };
        let log = vec![
            line(
                LogSide::Right,
                LogKind::Info,
                "Connecting to old.example.net:21",
            ),
            line(LogSide::Right, LogKind::Reply, "230- An older welcome"),
            line(LogSide::Right, LogKind::Reply, "230 Logged in."),
            line(
                LogSide::Left,
                LogKind::Info,
                "Connecting to other.example.net:21",
            ),
            line(LogSide::Left, LogKind::Reply, "230-Not for the right side"),
            line(
                LogSide::Right,
                LogKind::Info,
                "Connecting to site.example.net:21",
            ),
            line(LogSide::Right, LogKind::Reply, "220 Ready"),
            line(LogSide::Right, LogKind::Command, "USER tester"),
            line(LogSide::Right, LogKind::Reply, "230- Welcome to the site"),
            line(LogSide::Right, LogKind::Reply, "230-   Slots: 2 of 5"),
            line(LogSide::Right, LogKind::Reply, "230-"),
            line(LogSide::Right, LogKind::Reply, "230 User tester logged in."),
        ];
        // Of this connection only, of this side only, without the codes.
        assert_eq!(
            login_banner(&log, LogSide::Right).as_deref(),
            Some("Welcome to the site\n  Slots: 2 of 5\n")
        );
        assert_eq!(
            login_banner(&log, LogSide::Left).as_deref(),
            Some("Not for the right side")
        );
        // A site that only says the login worked has no welcome.
        let plain = vec![
            line(
                LogSide::Right,
                LogKind::Info,
                "Connecting to site.example.net:21",
            ),
            line(LogSide::Right, LogKind::Reply, "230 Logged in."),
        ];
        assert_eq!(login_banner(&plain, LogSide::Right), None);
        assert_eq!(login_banner(&[], LogSide::Right), None);
    }

    #[test]
    fn the_total_of_what_is_selected_counts_folders_only_when_told_to() {
        let row = |name: &str, kind, size| FileRow {
            name: name.to_owned(),
            raw_name: name.as_bytes().to_vec(),
            kind,
            size,
            modified: String::new(),
            permissions: String::new(),
            owner: String::new(),
        };
        let pane = Pane {
            title: String::new(),
            security: Security::Local,
            path: "/".to_owned(),
            rows: vec![
                row("folder", FileKind::Folder, Some(4096)),
                row("a.bin", FileKind::File, Some(1000)),
                row("b.bin", FileKind::File, Some(500)),
                row("unknown", FileKind::File, None),
                row("link", FileKind::Link, Some(7)),
            ],
            selected: [0, 1, 3, 4, 99].into(),
            show_hidden: true,
            tree: crate::tree::FolderTree::default(),
            sort: PaneSort::default(),
        };
        // Four rows that exist; the folder's own size left out by default.
        assert_eq!(pane.selection_total(false), (4, 1007));
        assert_eq!(pane.selection_total(true), (4, 5103));
        let none = Pane {
            selected: BTreeSet::new(),
            ..pane
        };
        assert_eq!(none.selection_total(true), (0, 0));
    }

    #[test]
    fn the_transfer_view_of_the_log_keeps_errors_and_what_is_said_about_the_queue() {
        let line = |side, kind| LogLine {
            side,
            kind,
            text: String::new(),
            time: String::new(),
        };
        let all = [
            line(LogSide::Left, LogKind::Command),
            line(LogSide::Right, LogKind::Reply),
            line(LogSide::Right, LogKind::Info),
            line(LogSide::Left, LogKind::Error),
            line(LogSide::App, LogKind::Info),
            line(LogSide::App, LogKind::Error),
        ];
        assert_eq!(
            all.iter()
                .filter(|line| LogView::Session.shows(line))
                .count(),
            6
        );
        let kept: Vec<_> = all
            .iter()
            .filter(|line| LogView::Transfers.shows(line))
            .map(|line| (line.side, line.kind))
            .collect();
        assert_eq!(
            kept,
            [
                (LogSide::Left, LogKind::Error),
                (LogSide::App, LogKind::Info),
                (LogSide::App, LogKind::Error)
            ]
        );
        assert_eq!(LogView::default(), LogView::Session);
    }
}
