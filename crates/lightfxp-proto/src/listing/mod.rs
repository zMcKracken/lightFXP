// SPDX-License-Identifier: GPL-3.0-or-later

//! Directory listings: `LIST`, `STAT -l` and `MLSD` output into entries.
//!
//! `LIST` has no specified format. The parsers accept what servers send in
//! practice (Unix `ls -l` in its many variants, and the DOS style of IIS) and
//! report lines they cannot read instead of guessing, so a session can fall
//! back to showing the raw listing. `MLSD` (RFC 3659) is machine-readable and
//! is parsed exactly.
//!
//! Names are raw bytes. A listing line carries no encoding information, and a
//! name that was decoded with the wrong charset could not be sent back to the
//! server to act on the file.

mod dos;
mod mlsd;
mod unix;

pub use mlsd::{MlsdLine, parse_mlsd_line, parse_timestamp};

/// What kind of object a listing entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// A symbolic link; its target may be a file or a directory.
    Symlink,
    /// A device, socket, pipe, or a type the server did not explain.
    Other,
}

/// A time of day from a listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeOfDay {
    /// 0..=23.
    pub hour: u8,
    /// 0..=59.
    pub minute: u8,
    /// 0..=60 when the listing has seconds.
    pub second: Option<u8>,
}

/// A modification time exactly as precise as the listing gave it.
///
/// `ls -l` prints either a time without a year (recent files) or a year
/// without a time (older files); this type keeps what was there instead of
/// inventing the rest. This crate has no clock, so resolving a missing year
/// takes today's date as an argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListingTime {
    /// The year, absent in `Jan  5 12:30`.
    pub year: Option<u16>,
    /// 1..=12.
    pub month: u8,
    /// 1..=31.
    pub day: u8,
    /// The time of day, absent in `Jan  5  2023`.
    pub time: Option<TimeOfDay>,
    /// True when the time is known to be UTC (`MLSD`); otherwise it is in the
    /// server's own time zone.
    pub utc: bool,
}

impl ListingTime {
    /// Builds a time after checking that every field is in range.
    #[must_use]
    pub fn new(
        year: Option<u16>,
        month: u8,
        day: u8,
        time: Option<TimeOfDay>,
        utc: bool,
    ) -> Option<Self> {
        let date_ok = (1..=12).contains(&month) && (1..=31).contains(&day);
        let time_ok =
            time.is_none_or(|t| t.hour <= 23 && t.minute <= 59 && t.second.is_none_or(|s| s <= 60));
        (date_ok && time_ok).then_some(Self {
            year,
            month,
            day,
            time,
            utc,
        })
    }

    /// The UTC date and time of a count of seconds since 1970-01-01 00:00:00 UTC.
    ///
    /// Used for local files, whose times come from the operating system as
    /// such a count. Times before 1970 or after the year 65535 give `None`.
    #[must_use]
    pub fn from_unix_seconds(seconds: u64) -> Option<Self> {
        let days = seconds / 86_400;
        let rest = seconds % 86_400;
        // Days to civil date, after Howard Hinnant's `civil_from_days`,
        // restricted to non-negative day counts.
        let shifted = days.checked_add(719_468)?;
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

        let time = TimeOfDay {
            hour: u8::try_from(rest / 3600).ok()?,
            minute: u8::try_from(rest % 3600 / 60).ok()?,
            second: Some(u8::try_from(rest % 60).ok()?),
        };
        Self::new(
            Some(u16::try_from(year).ok()?),
            u8::try_from(month).ok()?,
            u8::try_from(day).ok()?,
            Some(time),
            true,
        )
    }

    /// The year, inferring a missing one the way `ls` implies it.
    ///
    /// `ls -l` omits the year for files modified in roughly the last six
    /// months, so a date later in the calendar than today belongs to the
    /// previous year. One day of slack absorbs the difference between the
    /// server's time zone and the caller's.
    #[must_use]
    pub fn year_relative_to(&self, today_year: u16, today_month: u8, today_day: u8) -> u16 {
        if let Some(year) = self.year {
            return year;
        }
        let listed = (self.month, self.day);
        let tomorrow = (today_month, today_day.saturating_add(1));
        if listed > tomorrow {
            today_year.saturating_sub(1)
        } else {
            today_year
        }
    }
}

/// One entry of a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The name as the server sent it, without any path.
    pub name: Vec<u8>,
    /// What the entry is.
    pub kind: EntryKind,
    /// Size in bytes, when the listing gives one.
    pub size: Option<u64>,
    /// Modification time, when the listing gives one.
    pub modified: Option<ListingTime>,
    /// Unix permission bits including setuid, setgid and sticky (`0o7777` mask).
    pub mode: Option<u16>,
    /// Owner name or numeric id.
    pub owner: Option<Vec<u8>>,
    /// Group name or numeric id.
    pub group: Option<Vec<u8>>,
    /// Hard link count.
    pub links: Option<u64>,
    /// Where a symbolic link points.
    pub link_target: Option<Vec<u8>>,
}

impl Entry {
    /// An entry with only a name and a kind.
    #[must_use]
    pub fn new(name: Vec<u8>, kind: EntryKind) -> Self {
        Self {
            name,
            kind,
            size: None,
            modified: None,
            mode: None,
            owner: None,
            group: None,
            links: None,
            link_target: None,
        }
    }

    /// Whether this is the `.` or `..` entry.
    #[must_use]
    pub fn is_dot_entry(&self) -> bool {
        self.name == b"." || self.name == b".."
    }

    /// Whether the entry can be entered: a directory, or a link that might point to one.
    #[must_use]
    pub fn may_be_directory(&self) -> bool {
        matches!(self.kind, EntryKind::Directory | EntryKind::Symlink)
    }
}

/// The result of reading one line of `LIST` or `STAT -l` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListLine {
    /// The line describes an entry.
    Entry(Entry),
    /// The line is listing decoration: blank, or the `total N` header.
    Ignored,
    /// The line is in no format this crate knows.
    Unrecognised,
}

/// Reads one line of `LIST` or `STAT -l` output, detecting its format.
#[must_use]
pub fn parse_list_line(line: &[u8]) -> ListLine {
    let trimmed = line.trim_ascii();
    if trimmed.is_empty() || is_total_line(trimmed) {
        return ListLine::Ignored;
    }
    let parsed = match trimmed.first() {
        Some(byte) if byte.is_ascii_digit() => dos::parse(trimmed),
        Some(_) => unix::parse(trimmed),
        None => None,
    };
    parsed.map_or(ListLine::Unrecognised, ListLine::Entry)
}

/// `total 123`, the block count `ls -l` prints first.
fn is_total_line(line: &[u8]) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.strip_prefix(b"total").is_some_and(|rest| {
        rest.iter()
            .all(|byte| byte.is_ascii_digit() || *byte == b' ')
    })
}

/// Reads an unsigned decimal number, rejecting anything else, including overflow.
pub(crate) fn parse_u64(digits: &[u8]) -> Option<u64> {
    if digits.is_empty() {
        return None;
    }
    digits.iter().try_fold(0u64, |acc, &byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        acc.checked_mul(10)?.checked_add(u64::from(byte - b'0'))
    })
}

/// Reads a decimal number of at most `max_digits` digits that fits the target type.
pub(crate) fn parse_small<T: TryFrom<u64>>(digits: &[u8], max_digits: usize) -> Option<T> {
    if digits.len() > max_digits {
        return None;
    }
    T::try_from(parse_u64(digits)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(line: &str) -> Entry {
        match parse_list_line(line.as_bytes()) {
            ListLine::Entry(entry) => entry,
            other => panic!("{line:?} parsed as {other:?}"),
        }
    }

    #[test]
    fn decoration_lines_are_ignored() {
        for line in ["", "   ", "total 8", "total 0", "Total 123", "TOTAL 5"] {
            assert_eq!(
                parse_list_line(line.as_bytes()),
                ListLine::Ignored,
                "{line:?}"
            );
        }
    }

    #[test]
    fn a_file_named_total_is_not_decoration() {
        let entry = entry("-rw-r--r--   1 a b 10 Jan  1 00:00 total");
        assert_eq!(entry.name, b"total");
    }

    #[test]
    fn garbage_is_unrecognised() {
        for line in [
            "hello world",
            "213 End of Status",
            "ls: cannot access",
            "?????????? ? ? ? ? ? name",
        ] {
            assert_eq!(
                parse_list_line(line.as_bytes()),
                ListLine::Unrecognised,
                "{line:?}"
            );
        }
    }

    #[test]
    fn format_is_detected_per_line() {
        assert_eq!(
            entry("drwxr-xr-x 2 u g 4096 Jan  1  2020 unix").kind,
            EntryKind::Directory
        );
        assert_eq!(
            entry("01-02-20  03:04PM       <DIR>          dos").kind,
            EntryKind::Directory
        );
    }

    #[test]
    fn glftpd_stat_listing_sample() {
        // Captured from glftpd 2.17 in the Docker lab (`STAT -l` and `STAT -la /`).
        let file = entry("-rw-r--r--   1 tester   NoGroup      4096 Nov 29 18:28 p036550.bin");
        assert_eq!(file.name, b"p036550.bin");
        assert_eq!(file.kind, EntryKind::File);
        assert_eq!(file.size, Some(4096));
        assert_eq!(file.owner.as_deref(), Some(&b"tester"[..]));
        assert_eq!(file.group.as_deref(), Some(&b"NoGroup"[..]));
        assert_eq!(file.mode, Some(0o644));

        let dot = entry("drwxrwxrwx   1 glftpd   glftpd         22 Nov 29 18:28 .");
        assert!(dot.is_dot_entry());
        assert_eq!(dot.mode, Some(0o777));
    }

    #[test]
    fn year_inference() {
        let no_year = |month, day| ListingTime::new(None, month, day, None, false).unwrap();
        // Today: 2026-11-29.
        assert_eq!(no_year(11, 29).year_relative_to(2026, 11, 29), 2026);
        assert_eq!(no_year(6, 1).year_relative_to(2026, 11, 29), 2026);
        assert_eq!(
            no_year(11, 30).year_relative_to(2026, 11, 29),
            2026,
            "one day of slack"
        );
        assert_eq!(no_year(12, 1).year_relative_to(2026, 11, 29), 2025);
        assert_eq!(no_year(12, 31).year_relative_to(2026, 1, 1), 2025);
        let with_year = ListingTime::new(Some(1999), 12, 31, None, false).unwrap();
        assert_eq!(with_year.year_relative_to(2026, 1, 1), 1999);
    }

    #[test]
    fn unix_seconds_to_calendar() {
        let at = |seconds| {
            let time = ListingTime::from_unix_seconds(seconds).unwrap();
            let clock = time.time.unwrap();
            (
                time.year.unwrap(),
                time.month,
                time.day,
                clock.hour,
                clock.minute,
                clock.second.unwrap(),
            )
        };
        assert_eq!(at(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(at(86_399), (1970, 1, 1, 23, 59, 59));
        assert_eq!(
            at(951_782_400),
            (2000, 2, 29, 0, 0, 0),
            "leap day of a century divisible by 400"
        );
        assert_eq!(at(1_709_251_199), (2024, 2, 29, 23, 59, 59));
        assert_eq!(at(1_709_251_200), (2024, 3, 1, 0, 0, 0));
        assert_eq!(at(1_795_983_068), (2026, 11, 29, 20, 11, 8));
        assert_eq!(
            at(4_102_444_800),
            (2100, 1, 1, 0, 0, 0),
            "2100 is not a leap year"
        );
        assert!(ListingTime::from_unix_seconds(0).unwrap().utc);
        assert!(ListingTime::from_unix_seconds(u64::MAX).is_none());
    }

    #[test]
    fn listing_time_range_checks() {
        let time = |hour, minute, second| {
            Some(TimeOfDay {
                hour,
                minute,
                second,
            })
        };
        assert!(ListingTime::new(None, 0, 1, None, false).is_none());
        assert!(ListingTime::new(None, 13, 1, None, false).is_none());
        assert!(ListingTime::new(None, 1, 0, None, false).is_none());
        assert!(ListingTime::new(None, 1, 32, None, false).is_none());
        assert!(ListingTime::new(None, 1, 1, time(24, 0, None), false).is_none());
        assert!(ListingTime::new(None, 1, 1, time(0, 60, None), false).is_none());
        assert!(ListingTime::new(None, 1, 1, time(0, 0, Some(61)), false).is_none());
        assert!(ListingTime::new(None, 1, 1, time(23, 59, Some(60)), false).is_some());
    }

    #[test]
    fn number_helpers() {
        assert_eq!(parse_u64(b"0"), Some(0));
        assert_eq!(parse_u64(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(parse_u64(b"18446744073709551616"), None);
        assert_eq!(parse_u64(b""), None);
        assert_eq!(parse_u64(b"12a"), None);
        assert_eq!(parse_u64(b"-1"), None);
        assert_eq!(parse_small::<u8>(b"255", 3), Some(255));
        assert_eq!(parse_small::<u8>(b"256", 3), None);
        assert_eq!(parse_small::<u8>(b"0012", 3), None);
    }
}
