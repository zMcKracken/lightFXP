// SPDX-License-Identifier: GPL-3.0-or-later

//! DOS style lines, as sent by Microsoft IIS and servers imitating it.
//!
//! ```text
//! 01-05-23  12:30PM       <DIR>          Documents
//! 11-29-2026  06:28PM              4096 file name.bin
//! ```
//!
//! The date is month-day-year. The format carries no permissions or owners.

use super::{Entry, EntryKind, ListingTime, TimeOfDay, parse_small, parse_u64};

pub(super) fn parse(line: &[u8]) -> Option<Entry> {
    let (date, rest) = next_token(line)?;
    let (time, rest) = next_token(rest)?;
    let (size_or_dir, rest) = next_token(rest)?;

    let name = rest.trim_ascii_start();
    if name.is_empty() {
        return None;
    }

    let (year, month, day) = parse_date(date)?;
    let time = parse_time(time)?;

    let mut entry = if size_or_dir.eq_ignore_ascii_case(b"<DIR>") {
        Entry::new(name.to_vec(), EntryKind::Directory)
    } else {
        let mut entry = Entry::new(name.to_vec(), EntryKind::File);
        entry.size = Some(parse_u64(size_or_dir)?);
        entry
    };
    entry.modified = Some(ListingTime::new(Some(year), month, day, Some(time), false)?);
    Some(entry)
}

/// Splits off the first whitespace-delimited token.
fn next_token(input: &[u8]) -> Option<(&[u8], &[u8])> {
    let input = input.trim_ascii_start();
    if input.is_empty() {
        return None;
    }
    let end = input
        .iter()
        .position(|&byte| byte == b' ' || byte == b'\t')
        .unwrap_or(input.len());
    input.split_at_checked(end)
}

/// `MM-DD-YY` or `MM-DD-YYYY`.
fn parse_date(text: &[u8]) -> Option<(u16, u8, u8)> {
    let mut parts = text.split(|&byte| byte == b'-');
    let month = parse_small::<u8>(parts.next()?, 2)?;
    let day = parse_small::<u8>(parts.next()?, 2)?;
    let year_text = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let year = match year_text.len() {
        // Two-digit years: IIS wraps at 2000, and FTP did not exist before 1971.
        2 => match parse_small::<u16>(year_text, 2)? {
            short @ 70..=99 => 1900 + short,
            short => 2000 + short,
        },
        4 => parse_small::<u16>(year_text, 4)?,
        _ => return None,
    };
    Some((year, month, day))
}

/// `HH:MMAM`, `HH:MMPM` or 24-hour `HH:MM`.
fn parse_time(text: &[u8]) -> Option<TimeOfDay> {
    let (clock, meridiem) = match text.split_last_chunk::<2>() {
        Some((clock, suffix)) if suffix.eq_ignore_ascii_case(b"AM") => (clock, Some(false)),
        Some((clock, suffix)) if suffix.eq_ignore_ascii_case(b"PM") => (clock, Some(true)),
        _ => (text, None),
    };
    let mut parts = clock.split(|&byte| byte == b':');
    let hour = parse_small::<u8>(parts.next()?, 2)?;
    let minute = parse_small::<u8>(parts.next()?, 2)?;
    if parts.next().is_some() {
        return None;
    }
    let hour = match meridiem {
        None => hour,
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(false) => hour % 12,
        Some(true) => hour % 12 + 12,
    };
    Some(TimeOfDay {
        hour,
        minute,
        second: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(line: &str) -> Entry {
        parse(line.as_bytes()).unwrap_or_else(|| panic!("{line:?} did not parse"))
    }

    fn when(e: &Entry) -> (u16, u8, u8, u8, u8) {
        let modified = e.modified.unwrap();
        let time = modified.time.unwrap();
        (
            modified.year.unwrap(),
            modified.month,
            modified.day,
            time.hour,
            time.minute,
        )
    }

    #[test]
    fn directory() {
        let e = entry("01-05-23  12:30PM       <DIR>          Documents");
        assert_eq!(e.kind, EntryKind::Directory);
        assert_eq!(e.name, b"Documents");
        assert_eq!(e.size, None);
        assert_eq!(when(&e), (2023, 1, 5, 12, 30));
        assert_eq!(e.mode, None);
    }

    #[test]
    fn file_with_four_digit_year_and_spaces_in_name() {
        let e = entry("11-29-2026  06:28PM              4096 file name.bin");
        assert_eq!(e.kind, EntryKind::File);
        assert_eq!(e.name, b"file name.bin");
        assert_eq!(e.size, Some(4096));
        assert_eq!(when(&e), (2026, 11, 29, 18, 28));
    }

    #[test]
    fn twelve_hour_clock_edges() {
        let hour = |text: &str| parse_time(text.as_bytes()).map(|time| time.hour);
        assert_eq!(hour("12:00AM"), Some(0));
        assert_eq!(hour("01:00AM"), Some(1));
        assert_eq!(hour("11:59AM"), Some(11));
        assert_eq!(hour("12:00PM"), Some(12));
        assert_eq!(hour("01:00pm"), Some(13));
        assert_eq!(hour("11:59PM"), Some(23));
        assert_eq!(hour("13:00PM"), None);
        assert_eq!(hour("00:00AM"), None);
        assert_eq!(hour("23:15"), Some(23));
        assert_eq!(hour("00:00"), Some(0));
    }

    #[test]
    fn two_digit_years_wrap_at_1970() {
        assert_eq!(parse_date(b"01-01-70"), Some((1970, 1, 1)));
        assert_eq!(parse_date(b"12-31-99"), Some((1999, 12, 31)));
        assert_eq!(parse_date(b"01-01-00"), Some((2000, 1, 1)));
        assert_eq!(parse_date(b"01-01-69"), Some((2069, 1, 1)));
    }

    #[test]
    fn invalid_lines() {
        for line in [
            "",
            "01-05-23",
            "01-05-23  12:30PM",
            "01-05-23  12:30PM  <DIR>",
            "01-05-23  12:30PM  <DIR>   ",
            "01-05-23  12:30PM  12x  name",
            "13-05-23  12:30PM  <DIR>  name",
            "01-32-23  12:30PM  <DIR>  name",
            "01-05-123  12:30PM  <DIR>  name",
            "01/05/23  12:30PM  <DIR>  name",
            "01-05-23  25:30  <DIR>  name",
            "01-05-23  12:30:00PM  <DIR>  name",
            "2023-01-05 12:30 name",
        ] {
            assert!(parse(line.as_bytes()).is_none(), "{line:?}");
        }
    }
}
