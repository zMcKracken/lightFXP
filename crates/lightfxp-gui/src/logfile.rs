// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP's "Logging": the dialogue with the servers and the fate of
//! each transfer, written to files as they happen.
//!
//! One run of the application is one session. With "Store logs in unique
//! session folders" it gets a folder of its own holding `session.log` and
//! `transfers.log`; without, the two files are named after the moment the
//! session began. Times are UTC. Passwords never reach these files: the
//! engine masks them before a line is logged at all.

use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use lightfxp_config::settings::Logging;

/// What a line of the dialogue belongs to, for the "Server:" switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// Nothing is being transferred: logging in, browsing, commands.
    Session,
    /// An upload is under way.
    Upload,
    /// A download is under way.
    Download,
    /// A transfer between two sites is under way.
    SiteToSite,
}

/// How a transfer ended, for the "File Transfer:" switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It arrived.
    Successful,
    /// It did not.
    Failed,
    /// It was left out by a rule.
    Skipped,
}

/// The log files of one session.
pub struct SessionLog {
    options: Logging,
    session: Option<File>,
    transfers: Option<File>,
    session_path: PathBuf,
    transfers_path: PathBuf,
    /// Bytes written to the session log, for "Limit session log size".
    written: u64,
    full: bool,
}

/// Seconds since 1970 as `YYYY-MM-DD`, `HH:MM:SS` in UTC.
fn date_and_time(seconds: u64) -> (String, String) {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    // Days to a date in the proleptic Gregorian calendar (Howard Hinnant's
    // algorithm), with March as the first month so leap days come last.
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (
        format!("{year:04}-{month:02}-{day:02}"),
        format!("{:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60),
    )
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// Removes the oldest sessions of a log folder beyond the number to keep.
/// Sessions are told by their names, which begin with the moment they
/// started; nothing else in the folder is touched.
fn prune(folder: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    // A session is a folder, or the pair of files that share a stamp.
    let mut sessions: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stamp = name.get(..17)?;
            let looks_like_one = stamp.as_bytes().get(10) == Some(&b'_')
                && stamp
                    .bytes()
                    .enumerate()
                    .all(|(index, byte)| matches!(index, 4 | 7 | 10) || byte.is_ascii_digit());
            looks_like_one.then(|| stamp.to_owned())
        })
        .collect();
    sessions.sort();
    sessions.dedup();
    let excess = sessions.len().saturating_sub(keep);
    for stamp in sessions.iter().take(excess) {
        let _ = std::fs::remove_dir_all(folder.join(stamp));
        for suffix in ["-session.log", "-transfers.log"] {
            let _ = std::fs::remove_file(folder.join(format!("{stamp}{suffix}")));
        }
    }
}

impl SessionLog {
    /// Starts the log files of a session beginning now in `folder`.
    /// Returns nothing when logging is off. Files are made when the first
    /// line is written, so a session in which nothing happens leaves none.
    #[must_use]
    pub fn start(options: &Logging, folder: &Path) -> Option<Self> {
        Self::start_at(options, folder, now())
    }

    /// The same for a session that began at a given moment.
    #[must_use]
    pub fn start_at(options: &Logging, folder: &Path, started: u64) -> Option<Self> {
        if !options.enabled {
            return None;
        }
        let (date, time) = date_and_time(started);
        let stamp = format!("{date}_{}", time.replace(':', ""));
        let (session_path, transfers_path) = if options.session_folders {
            let own = folder.join(&stamp);
            (own.join("session.log"), own.join("transfers.log"))
        } else {
            (
                folder.join(format!("{stamp}-session.log")),
                folder.join(format!("{stamp}-transfers.log")),
            )
        };
        // FlashFXP "Number of logs to store on disk (0 = unlimited)". The
        // session about to start counts among those to keep.
        if options.keep_logs > 0 {
            prune(folder, options.keep_logs as usize - 1);
        }
        Some(Self {
            options: options.clone(),
            session: None,
            transfers: None,
            session_path,
            transfers_path,
            written: 0,
            full: false,
        })
    }

    /// Where the dialogue is written.
    #[must_use]
    pub fn session_path(&self) -> &Path {
        &self.session_path
    }

    /// Where the fate of each transfer is written.
    #[must_use]
    pub fn transfers_path(&self) -> &Path {
        &self.transfers_path
    }

    fn open(path: &Path) -> Option<File> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        File::options().create(true).append(true).open(path).ok()
    }

    /// Writes a line of the dialogue, if lines of its kind are logged.
    /// `tag` says which side it belongs to, as in the status window.
    pub fn line(&mut self, activity: Activity, tag: &str, text: &str) {
        let wanted = match activity {
            Activity::Session => self.options.session,
            Activity::Upload => self.options.uploads,
            Activity::Download => self.options.downloads,
            Activity::SiteToSite => self.options.site_to_site,
        };
        if !wanted || self.full {
            return;
        }
        if self.session.is_none() {
            self.session = Self::open(&self.session_path);
        }
        let Some(file) = &mut self.session else {
            return;
        };
        let (_, time) = date_and_time(now());
        // A line of the dialogue is one line here, whatever it holds.
        let text = text.replace(['\r', '\n'], " ");
        let line = format!("{time} {tag} {text}\n");
        // FlashFXP "Limit session log size (MB)".
        let limit = u64::from(self.options.limit_megabytes) * 1024 * 1024;
        if limit > 0 && self.written + line.len() as u64 > limit {
            let _ = file.write_all(b"-- the size limit of the session log was reached --\n");
            self.full = true;
            return;
        }
        if file.write_all(line.as_bytes()).is_ok() {
            self.written += line.len() as u64;
        }
    }

    /// Writes how a transfer ended, if endings of that kind are logged.
    pub fn transfer(&mut self, fate: Fate, name: &str, detail: &str) {
        let (wanted, word) = match fate {
            Fate::Successful => (self.options.successful, "OK     "),
            Fate::Failed => (self.options.failed, "FAILED "),
            Fate::Skipped => (self.options.skipped, "SKIPPED"),
        };
        if wanted {
            let detail = if detail.is_empty() {
                String::new()
            } else {
                format!("  ({detail})")
            };
            self.transfer_line(&format!("{word}  {name}{detail}"));
        }
    }

    /// Writes the tally of a queue that finished, if summaries are logged.
    pub fn summary(&mut self, done: usize, failed: usize, skipped: usize) {
        if self.options.summary {
            self.transfer_line(&format!(
                "SUMMARY  {done} done, {failed} failed, {skipped} skipped"
            ));
        }
    }

    fn transfer_line(&mut self, text: &str) {
        if self.transfers.is_none() {
            self.transfers = Self::open(&self.transfers_path);
        }
        if let Some(file) = &mut self.transfers {
            let (date, time) = date_and_time(now());
            let text = text.replace(['\r', '\n'], " ");
            let _ = writeln!(file, "{date} {time}  {text}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Logging {
        Logging {
            enabled: true,
            ..Logging::default()
        }
    }

    fn lines(path: &Path) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            // Without the time of day, which is whenever the test ran.
            .map(|line| {
                line.split_once(' ')
                    .map_or(line, |(_, rest)| rest)
                    .to_owned()
            })
            .collect()
    }

    #[test]
    fn dates_from_seconds() {
        assert_eq!(
            date_and_time(0),
            ("1970-01-01".to_owned(), "00:00:00".to_owned())
        );
        assert_eq!(
            date_and_time(1_600_000_000),
            ("2020-09-13".to_owned(), "12:26:40".to_owned())
        );
        // The last day of a leap February, and the day after.
        assert_eq!(date_and_time(1_709_251_199).0, "2024-02-29");
        assert_eq!(date_and_time(1_709_251_200).0, "2024-03-01");
        assert_eq!(
            date_and_time(951_782_400).0,
            "2000-02-29",
            "2000 was a leap year"
        );
        assert_eq!(
            date_and_time(4_107_542_399).0,
            "2100-02-28",
            "2100 will not be"
        );
        assert_eq!(date_and_time(4_107_542_400).0, "2100-03-01");
        assert_eq!(
            date_and_time(1_795_996_799),
            ("2026-11-29".to_owned(), "23:59:59".to_owned())
        );
    }

    #[test]
    fn nothing_is_written_unless_logging_is_on_and_something_happens() {
        let folder = tempfile::tempdir().unwrap();
        assert!(SessionLog::start(&Logging::default(), folder.path()).is_none());
        let log = SessionLog::start(&on(), folder.path()).unwrap();
        drop(log);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_session_in_a_folder_of_its_own_or_in_two_named_files() {
        let folder = tempfile::tempdir().unwrap();
        let mut log = SessionLog::start_at(&on(), folder.path(), 1_600_000_000).unwrap();
        assert_eq!(
            log.session_path(),
            folder.path().join("2020-09-13_122640/session.log")
        );
        log.line(Activity::Session, "[R]", "USER tester");
        log.line(Activity::Session, "[R]", "331 Password\r\nrequired");
        log.transfer(Fate::Successful, "a.bin", "");
        assert_eq!(
            lines(log.session_path()),
            ["[R] USER tester", "[R] 331 Password  required"],
            "one line of dialogue is one line of the file"
        );
        assert!(
            log.transfers_path()
                .ends_with("2020-09-13_122640/transfers.log")
        );
        assert_eq!(
            std::fs::read_to_string(log.transfers_path())
                .unwrap()
                .lines()
                .count(),
            1
        );

        let flat = Logging {
            session_folders: false,
            ..on()
        };
        let mut log = SessionLog::start_at(&flat, folder.path(), 1_600_000_060).unwrap();
        log.line(Activity::Session, "[L]", "NOOP");
        assert!(
            folder
                .path()
                .join("2020-09-13_122740-session.log")
                .is_file()
        );
        assert_eq!(
            log.transfers_path(),
            folder.path().join("2020-09-13_122740-transfers.log")
        );
    }

    #[test]
    fn each_kind_of_line_is_logged_only_if_asked_for() {
        let folder = tempfile::tempdir().unwrap();
        let cases = [
            (Activity::Session, "session"),
            (Activity::Upload, "upload"),
            (Activity::Download, "download"),
            (Activity::SiteToSite, "site to site"),
        ];
        for (index, (off, _)) in cases.iter().enumerate() {
            let options = Logging {
                session: *off != Activity::Session,
                uploads: *off != Activity::Upload,
                downloads: *off != Activity::Download,
                site_to_site: *off != Activity::SiteToSite,
                ..on()
            };
            let mut log =
                SessionLog::start_at(&options, folder.path(), 1_600_000_000 + index as u64)
                    .unwrap();
            for (activity, text) in cases {
                log.line(activity, "[R]", text);
            }
            let written = lines(log.session_path());
            let expected: Vec<String> = cases
                .iter()
                .filter(|(activity, _)| activity != off)
                .map(|(_, text)| format!("[R] {text}"))
                .collect();
            assert_eq!(written, expected, "{off:?} switched off");
        }

        // The same for how transfers end, and the summary.
        for (index, off) in ["successful", "failed", "skipped", "summary"]
            .iter()
            .enumerate()
        {
            let options = Logging {
                successful: *off != "successful",
                failed: *off != "failed",
                skipped: *off != "skipped",
                summary: *off != "summary",
                ..on()
            };
            let mut log =
                SessionLog::start_at(&options, folder.path(), 1_600_001_000 + index as u64)
                    .unwrap();
            log.transfer(Fate::Successful, "ok.bin", "");
            log.transfer(Fate::Failed, "bad.bin", "550 No such file");
            log.transfer(Fate::Skipped, "old.bin", "skip list");
            log.summary(1, 1, 1);
            let text = std::fs::read_to_string(log.transfers_path()).unwrap();
            assert_eq!(
                text.contains("OK       ok.bin"),
                *off != "successful",
                "{text}"
            );
            assert_eq!(
                text.contains("FAILED   bad.bin  (550 No such file)"),
                *off != "failed",
                "{text}"
            );
            assert_eq!(
                text.contains("SKIPPED  old.bin  (skip list)"),
                *off != "skipped"
            );
            assert_eq!(
                text.contains("SUMMARY  1 done, 1 failed, 1 skipped"),
                *off != "summary"
            );
            assert_eq!(text.lines().count(), 3, "{off} switched off: {text}");
        }
    }

    #[test]
    fn the_session_log_stops_at_its_size_limit() {
        let folder = tempfile::tempdir().unwrap();
        let options = Logging {
            limit_megabytes: 1,
            ..on()
        };
        let mut log = SessionLog::start_at(&options, folder.path(), 1_600_000_000).unwrap();
        let long = "x".repeat(1000);
        for _ in 0..2000 {
            log.line(Activity::Session, "[R]", &long);
        }
        let size = std::fs::metadata(log.session_path()).unwrap().len();
        assert!(size <= 1024 * 1024 + 100, "{size}");
        assert!(size > 1024 * 1024 - 2000, "{size}");
        let text = std::fs::read_to_string(log.session_path()).unwrap();
        assert!(text.ends_with("-- the size limit of the session log was reached --\n"));
        assert_eq!(text.matches("size limit").count(), 1, "said once");
        // The transfer log is not what the limit is about.
        log.transfer(Fate::Successful, "a.bin", "");
        assert!(log.transfers_path().is_file());
    }

    #[test]
    fn only_the_newest_sessions_are_kept() {
        for session_folders in [true, false] {
            let folder = tempfile::tempdir().unwrap();
            std::fs::write(folder.path().join("notes.txt"), b"not a log").unwrap();
            let options = Logging {
                keep_logs: 3,
                session_folders,
                ..on()
            };
            for index in 0..6u64 {
                let mut log =
                    SessionLog::start_at(&options, folder.path(), 1_600_000_000 + index * 60)
                        .unwrap();
                log.line(Activity::Session, "[R]", "NOOP");
                log.transfer(Fate::Successful, "a.bin", "");
            }
            let mut names: Vec<String> = std::fs::read_dir(folder.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name != "notes.txt")
                .map(|name| name[..17].to_owned())
                .collect();
            names.sort();
            names.dedup();
            assert_eq!(
                names,
                [
                    "2020-09-13_122940",
                    "2020-09-13_123040",
                    "2020-09-13_123140"
                ],
                "session folders: {session_folders}"
            );
            assert!(
                folder.path().join("notes.txt").exists(),
                "nothing else is touched"
            );
        }
        // One keeps only the session under way.
        let folder = tempfile::tempdir().unwrap();
        let options = Logging {
            keep_logs: 1,
            ..on()
        };
        for index in 0..3u64 {
            let mut log =
                SessionLog::start_at(&options, folder.path(), 1_600_000_000 + index * 60).unwrap();
            log.line(Activity::Session, "[R]", "NOOP");
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
        assert!(
            folder
                .path()
                .join("2020-09-13_122840/session.log")
                .is_file()
        );

        // Zero keeps everything.
        let folder = tempfile::tempdir().unwrap();
        let options = Logging {
            keep_logs: 0,
            ..on()
        };
        for index in 0..5u64 {
            let mut log =
                SessionLog::start_at(&options, folder.path(), 1_600_000_000 + index * 60).unwrap();
            log.line(Activity::Session, "[R]", "NOOP");
        }
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 5);
    }
}
