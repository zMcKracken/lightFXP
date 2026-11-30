// SPDX-License-Identifier: GPL-3.0-or-later

//! The link between the interface and the engine.
//!
//! The engine runs on its own threads. The interface sends it requests and,
//! once per frame, takes whatever events have arrived and folds them into the
//! view models. Nothing here blocks the interface.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;
use lightfxp_engine::service::{self, Event, Request};
use lightfxp_proto::{Entry, EntryKind, ListingTime};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::model::{FileKind, FileRow};

/// A running engine and the runtime that drives it.
pub struct Live {
    requests: UnboundedSender<Request>,
    events: UnboundedReceiver<Event>,
    /// Kept alive for as long as the interface is; dropping it stops the engine.
    _runtime: tokio::runtime::Runtime,
}

impl Live {
    /// Starts the engine. It asks `ctx` for a repaint whenever it has news.
    pub fn start(ctx: egui::Context) -> std::io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("lightfxp-engine")
            .enable_all()
            .build()?;
        let engine = {
            let _inside = runtime.enter();
            service::start(Arc::new(move || ctx.request_repaint()))
        };
        Ok(Self {
            requests: engine.requests,
            events: engine.events,
            _runtime: runtime,
        })
    }

    /// Queues a request for the engine.
    pub fn send(&self, request: Request) {
        // The engine only stops when the application does.
        let _ = self.requests.send(request);
    }

    /// The next event, if one is waiting.
    pub fn next_event(&mut self) -> Option<Event> {
        self.events.try_recv().ok()
    }
}

/// The directory a local pane starts in.
#[must_use]
pub fn home_directory() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Turns a listing into rows: folders first, then by name without regard to case.
#[must_use]
pub fn rows(entries: &[Entry]) -> Vec<FileRow> {
    let mut rows: Vec<FileRow> = entries.iter().map(row).collect();
    rows.sort_by_cached_key(|row| (row.kind != FileKind::Folder, row.name.to_lowercase()));
    rows
}

/// One entry of a listing as a row.
#[must_use]
pub fn row(entry: &Entry) -> FileRow {
    let owner = match (&entry.owner, &entry.group) {
        (Some(owner), Some(group)) => format!(
            "{} {}",
            String::from_utf8_lossy(owner),
            String::from_utf8_lossy(group)
        ),
        (Some(owner), None) => String::from_utf8_lossy(owner).into_owned(),
        _ => String::new(),
    };
    FileRow {
        name: String::from_utf8_lossy(&entry.name).into_owned(),
        raw_name: entry.name.clone(),
        kind: match entry.kind {
            EntryKind::Directory => FileKind::Folder,
            EntryKind::Symlink => FileKind::Link,
            EntryKind::File | EntryKind::Other => FileKind::File,
        },
        size: entry.size,
        modified: entry.modified.as_ref().map_or_else(String::new, modified),
        permissions: entry
            .mode
            .map_or_else(String::new, |mode| permissions(entry.kind, mode)),
        owner,
    }
}

/// A listing time with as much as the listing gave: date and time, date only
/// for old files, or month, day and time for recent ones.
fn modified(time: &ListingTime) -> String {
    let clock = time.time.map_or_else(String::new, |clock| {
        format!(" {:02}:{:02}", clock.hour, clock.minute)
    });
    match time.year {
        Some(year) => format!("{year:04}-{:02}-{:02}{clock}", time.month, time.day),
        None => format!("{:02}-{:02}{clock}", time.month, time.day),
    }
}

/// `drwxr-xr-x` from a kind and permission bits.
fn permissions(kind: EntryKind, mode: u16) -> String {
    let mut text = String::with_capacity(10);
    text.push(match kind {
        EntryKind::Directory => 'd',
        EntryKind::Symlink => 'l',
        EntryKind::File | EntryKind::Other => '-',
    });
    for (shift, special, set_letter, unset_letter) in [
        (6u16, 0o4000u16, 's', 'S'),
        (3, 0o2000, 's', 'S'),
        (0, 0o1000, 't', 'T'),
    ] {
        let bits = mode >> shift;
        text.push(if bits & 0o4 == 0 { '-' } else { 'r' });
        text.push(if bits & 0o2 == 0 { '-' } else { 'w' });
        let executable = bits & 0o1 != 0;
        text.push(match (mode & special != 0, executable) {
            (true, true) => set_letter,
            (true, false) => unset_letter,
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    text
}

#[cfg(test)]
mod tests {
    use lightfxp_proto::TimeOfDay;

    use super::*;

    #[test]
    fn permission_strings() {
        assert_eq!(permissions(EntryKind::File, 0o644), "-rw-r--r--");
        assert_eq!(permissions(EntryKind::Directory, 0o755), "drwxr-xr-x");
        assert_eq!(permissions(EntryKind::Directory, 0o1777), "drwxrwxrwt");
        assert_eq!(permissions(EntryKind::File, 0o4755), "-rwsr-xr-x");
        assert_eq!(permissions(EntryKind::File, 0o2644), "-rw-r-Sr--");
        assert_eq!(permissions(EntryKind::Symlink, 0o777), "lrwxrwxrwx");
        assert_eq!(permissions(EntryKind::File, 0), "----------");
    }

    #[test]
    fn modification_times() {
        let clock = Some(TimeOfDay {
            hour: 8,
            minute: 5,
            second: None,
        });
        let full = ListingTime {
            year: Some(2026),
            month: 3,
            day: 9,
            time: clock,
            utc: false,
        };
        assert_eq!(modified(&full), "2026-03-09 08:05");
        let old = ListingTime {
            year: Some(2021),
            month: 12,
            day: 31,
            time: None,
            utc: false,
        };
        assert_eq!(modified(&old), "2021-12-31");
        let recent = ListingTime {
            year: None,
            month: 11,
            day: 29,
            time: clock,
            utc: false,
        };
        assert_eq!(modified(&recent), "11-29 08:05");
    }

    #[test]
    fn rows_are_sorted_with_folders_first() {
        let entry = |name: &str, kind| Entry::new(name.as_bytes().to_vec(), kind);
        let listed = [
            entry("zeta.txt", EntryKind::File),
            entry("Beta", EntryKind::Directory),
            entry("alpha.txt", EntryKind::File),
            entry("alpha", EntryKind::Directory),
        ];
        let names: Vec<String> = rows(&listed).into_iter().map(|row| row.name).collect();
        assert_eq!(names, ["alpha", "Beta", "alpha.txt", "zeta.txt"]);
    }

    #[test]
    fn raw_names_survive_for_requests() {
        let entry = Entry::new(b"\xcf\xf0\xe8.txt".to_vec(), EntryKind::File);
        let converted = rows(&[entry]);
        assert_eq!(converted[0].raw_name, b"\xcf\xf0\xe8.txt");
        assert!(converted[0].name.contains('\u{fffd}'));
    }
}
