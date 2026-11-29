// SPDX-License-Identifier: GPL-3.0-or-later

//! Unix `ls -l` style lines, as sent for `LIST` and `STAT -l`.
//!
//! ```text
//! -rw-r--r--   1 tester   NoGroup      4096 Nov 29 18:28 file.bin
//! drwxr-xr-x   2 0        0            4096 Jan  5  2023 old dir
//! lrwxrwxrwx   1 root     root           11 Mar  3 09:12 link -> /some/where
//! ```
//!
//! The columns between the permissions and the size vary (no link count, no
//! group, group names with spaces), so the parser anchors on the date: it
//! looks for the first place where a number is followed by something that
//! reads as a date, takes the number as the size, and everything after the
//! date as the name.

use super::{Entry, EntryKind, ListingTime, TimeOfDay, parse_small, parse_u64};

/// How far into the line the date may start, counted in columns.
const MAX_DATE_COLUMN: usize = 12;

struct Token<'a> {
    text: &'a [u8],
    /// Offset just past the token in the line.
    end: usize,
}

pub(super) fn parse(line: &[u8]) -> Option<Entry> {
    let tokens = tokenize(line);
    let (kind, mode) = parse_permissions(tokens.first()?.text)?;

    // Find the size column and the date that follows it.
    let (size_index, (modified, date_len)) =
        (1..MAX_DATE_COLUMN.min(tokens.len())).find_map(|index| {
            parse_u64(tokens.get(index)?.text)?;
            let date = parse_date(tokens.get(index + 1..)?)?;
            Some((index, date))
        })?;

    let last_date_token = tokens.get(size_index + date_len)?;
    let name = line.get(last_date_token.end..)?.trim_ascii_start();
    if name.is_empty() {
        return None;
    }

    let mut entry = Entry::new(name.to_vec(), kind);
    if kind == EntryKind::Symlink
        && let Some(arrow) = find(name, b" -> ")
    {
        let (link_name, target) = name.split_at_checked(arrow)?;
        entry.name = link_name.to_vec();
        entry.link_target = target.get(4..).map(<[u8]>::to_vec);
    }

    entry.mode = Some(mode);
    entry.modified = Some(modified);
    // A device shows `major, minor` where the size would be: the preceding
    // column ends with a comma, and the number is not a size.
    let is_device_number = tokens
        .get(size_index - 1)
        .is_some_and(|t| t.text.ends_with(b","));
    let columns_end = if is_device_number {
        size_index - 1
    } else {
        entry.size = tokens.get(size_index).and_then(|t| parse_u64(t.text));
        size_index
    };
    assign_owner_columns(&mut entry, tokens.get(1..columns_end).unwrap_or(&[]));
    Some(entry)
}

/// Interprets the columns between the permissions and the size.
fn assign_owner_columns(entry: &mut Entry, columns: &[Token<'_>]) {
    let text = |index: usize| columns.get(index).map(|token| token.text.to_vec());
    match columns.len() {
        0 => {}
        1 => match columns.first().and_then(|t| parse_u64(t.text)) {
            Some(links) => entry.links = Some(links),
            None => entry.owner = text(0),
        },
        2 => {
            if let Some(links) = columns.first().and_then(|t| parse_u64(t.text)) {
                // `links owner`, as sent by servers that omit the group.
                entry.links = Some(links);
                entry.owner = text(1);
            } else {
                entry.owner = text(0);
                entry.group = text(1);
            }
        }
        _ => {
            entry.links = columns.first().and_then(|t| parse_u64(t.text));
            entry.owner = text(1);
            // Group names may contain spaces: take everything that is left.
            let group: Vec<&[u8]> = columns
                .get(2..)
                .unwrap_or(&[])
                .iter()
                .map(|t| t.text)
                .collect();
            entry.group = Some(group.join(&b' '));
        }
    }
}

fn tokenize(line: &[u8]) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut start = None;
    for (index, &byte) in line.iter().enumerate() {
        let is_space = byte == b' ' || byte == b'\t';
        match (start, is_space) {
            (None, false) => start = Some(index),
            (Some(from), true) => {
                if let Some(text) = line.get(from..index) {
                    tokens.push(Token { text, end: index });
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start
        && let Some(text) = line.get(from..)
    {
        tokens.push(Token {
            text,
            end: line.len(),
        });
    }
    tokens
}

/// Reads `drwxr-xr-x` into a kind and permission bits.
fn parse_permissions(text: &[u8]) -> Option<(EntryKind, u16)> {
    let (&kind, rest) = text.split_first()?;
    let kind = match kind {
        b'-' => EntryKind::File,
        b'd' => EntryKind::Directory,
        b'l' => EntryKind::Symlink,
        b'b' | b'c' | b'p' | b's' | b'D' => EntryKind::Other,
        _ => return None,
    };
    let (bits, suffix) = rest.split_at_checked(9)?;
    // ACL, SELinux context and extended attribute markers.
    if !matches!(suffix, [] | [b'+' | b'.' | b'@']) {
        return None;
    }

    let mut mode = 0u16;
    for (index, &flag) in bits.iter().enumerate() {
        let bit = 0o400u16 >> index;
        let special = match index {
            2 => 0o4000,
            5 => 0o2000,
            _ => 0o1000,
        };
        match (index % 3, flag) {
            (_, b'-') => {}
            (0, b'r') | (1, b'w') | (2, b'x') => mode |= bit,
            (2, b's') if index != 8 => mode |= bit | special,
            (2, b'S') if index != 8 => mode |= special,
            (2, b't') if index == 8 => mode |= bit | special,
            (2, b'T') if index == 8 => mode |= special,
            _ => return None,
        }
    }
    Some((kind, mode))
}

/// Reads a date at the start of `tokens` and returns it with the number of tokens it spans.
fn parse_date(tokens: &[Token<'_>]) -> Option<(ListingTime, usize)> {
    let text = |index: usize| tokens.get(index).map(|token| token.text);
    let first = text(0)?;
    let second = text(1)?;

    // `2023-01-05 12:30`, from `ls --time-style=long-iso`.
    if let Some((year, month, day)) = parse_iso_date(first) {
        let time = parse_time(second)?;
        return Some((
            ListingTime::new(Some(year), month, day, Some(time), false)?,
            2,
        ));
    }

    // `Jan  5 ...` or, on some servers, `5 Jan ...`.
    let (month, day) = match (parse_month(first), parse_month(second)) {
        (Some(month), _) => (month, parse_small::<u8>(second, 2)?),
        (None, Some(month)) => (month, parse_small::<u8>(first, 2)?),
        (None, None) => return None,
    };
    let third = text(2)?;

    if let Some(time) = parse_time(third) {
        // `Jan  5 12:30:45 2023`: a time with seconds is followed by the year.
        if time.second.is_some()
            && let Some(year) = text(3).and_then(parse_year)
        {
            return Some((
                ListingTime::new(Some(year), month, day, Some(time), false)?,
                4,
            ));
        }
        return Some((ListingTime::new(None, month, day, Some(time), false)?, 3));
    }
    let year = parse_year(third)?;
    Some((ListingTime::new(Some(year), month, day, None, false)?, 3))
}

fn parse_month(text: &[u8]) -> Option<u8> {
    const MONTHS: [&[u8; 3]; 12] = [
        b"jan", b"feb", b"mar", b"apr", b"may", b"jun", b"jul", b"aug", b"sep", b"oct", b"nov",
        b"dec",
    ];
    let lower = text.to_ascii_lowercase();
    let position = MONTHS.iter().position(|month| lower == month.as_slice())?;
    u8::try_from(position + 1).ok()
}

fn parse_year(text: &[u8]) -> Option<u16> {
    if text.len() != 4 {
        return None;
    }
    parse_small::<u16>(text, 4).filter(|year| *year >= 1970)
}

/// `HH:MM` or `HH:MM:SS`.
fn parse_time(text: &[u8]) -> Option<TimeOfDay> {
    let mut parts = text.split(|&byte| byte == b':');
    let hour = parse_small::<u8>(parts.next()?, 2)?;
    let minute = parse_small::<u8>(parts.next()?, 2)?;
    let second = match parts.next() {
        Some(seconds) => Some(parse_small::<u8>(seconds, 2)?),
        None => None,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(TimeOfDay {
        hour,
        minute,
        second,
    })
}

/// `YYYY-MM-DD`.
fn parse_iso_date(text: &[u8]) -> Option<(u16, u8, u8)> {
    let mut parts = text.split(|&byte| byte == b'-');
    let year = parse_year(parts.next()?)?;
    let month = parse_small::<u8>(parts.next()?, 2)?;
    let day = parse_small::<u8>(parts.next()?, 2)?;
    parts.next().is_none().then_some((year, month, day))
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(line: &str) -> Entry {
        parse(line.as_bytes()).unwrap_or_else(|| panic!("{line:?} did not parse"))
    }

    #[expect(clippy::unnecessary_wraps, reason = "keeps the assertions short")]
    fn time(hour: u8, minute: u8) -> Option<TimeOfDay> {
        Some(TimeOfDay {
            hour,
            minute,
            second: None,
        })
    }

    #[expect(clippy::unnecessary_wraps, reason = "keeps the assertions short")]
    fn date(year: Option<u16>, month: u8, day: u8, time: Option<TimeOfDay>) -> Option<ListingTime> {
        Some(ListingTime {
            year,
            month,
            day,
            time,
            utc: false,
        })
    }

    #[test]
    fn regular_file_with_recent_date() {
        let e = entry("-rw-r--r--   1 tester   NoGroup      4096 Nov 29 18:28 file.bin");
        assert_eq!(e.name, b"file.bin");
        assert_eq!(e.kind, EntryKind::File);
        assert_eq!(e.size, Some(4096));
        assert_eq!(e.links, Some(1));
        assert_eq!(e.owner.as_deref(), Some(&b"tester"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"NoGroup"[..]));
        assert_eq!(e.mode, Some(0o644));
        assert_eq!(e.modified, date(None, 11, 29, time(18, 28)));
        assert_eq!(e.link_target, None);
    }

    #[test]
    fn directory_with_old_date() {
        let e = entry("drwxr-xr-x   2 0        0            4096 Jan  5  2023 old");
        assert_eq!(e.kind, EntryKind::Directory);
        assert_eq!(e.mode, Some(0o755));
        assert_eq!(e.modified, date(Some(2023), 1, 5, None));
        assert_eq!(e.owner.as_deref(), Some(&b"0"[..]));
    }

    #[test]
    fn names_with_spaces_and_dates_in_them() {
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 Jan  5 12:30 my file  v2.txt").name,
            b"my file  v2.txt"
        );
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 Jan  5 12:30 Dec 25 2020 party.jpg").name,
            b"Dec 25 2020 party.jpg"
        );
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 Jan  5  2021 12:30").name,
            b"12:30"
        );
    }

    #[test]
    fn symlink_is_split_from_its_target() {
        let e = entry("lrwxrwxrwx   1 root     root           11 Mar  3 09:12 link -> /some/where");
        assert_eq!(e.kind, EntryKind::Symlink);
        assert_eq!(e.name, b"link");
        assert_eq!(e.link_target.as_deref(), Some(&b"/some/where"[..]));
    }

    #[test]
    fn arrow_in_a_regular_file_name_is_kept() {
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 Jan  5 12:30 a -> b").name,
            b"a -> b"
        );
    }

    #[test]
    fn symlink_without_target() {
        let e = entry("lrwxrwxrwx 1 u g 5 Jan  5 12:30 dangling");
        assert_eq!(e.name, b"dangling");
        assert_eq!(e.link_target, None);
    }

    #[test]
    fn missing_group_column() {
        let e = entry("-rw-r--r--   1 owner       1234 Feb 10 08:00 nogroup.txt");
        assert_eq!(e.links, Some(1));
        assert_eq!(e.owner.as_deref(), Some(&b"owner"[..]));
        assert_eq!(e.group, None);
        assert_eq!(e.size, Some(1234));
    }

    #[test]
    fn missing_link_count_column() {
        let e = entry("-rw-r--r-- owner group 1234 Feb 10 08:00 nolinks.txt");
        assert_eq!(e.links, None);
        assert_eq!(e.owner.as_deref(), Some(&b"owner"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"group"[..]));
    }

    #[test]
    fn only_permissions_size_and_date() {
        let e = entry("-rw-r--r-- 1234 Feb 10 08:00 bare.txt");
        assert_eq!(e.size, Some(1234));
        assert_eq!(e.owner, None);
    }

    #[test]
    fn group_with_spaces() {
        let e = entry("-rw-r--r-- 1 jdoe Domain Users 77 Feb 10 08:00 f.txt");
        assert_eq!(e.owner.as_deref(), Some(&b"jdoe"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"Domain Users"[..]));
        assert_eq!(e.size, Some(77));
    }

    #[test]
    fn numeric_owner_that_looks_like_a_size_before_a_month_named_group() {
        // The size is the number immediately before the date, not an earlier one.
        let e = entry("-rw-r--r-- 1 1000 1000 42 Mar  1 10:00 x");
        assert_eq!(e.size, Some(42));
        assert_eq!(e.owner.as_deref(), Some(&b"1000"[..]));
    }

    #[test]
    fn large_sizes() {
        assert_eq!(
            entry("-rw-r--r-- 1 u g 107374182400 Mar  1 10:00 100g.mkv").size,
            Some(107_374_182_400)
        );
    }

    #[test]
    fn device_numbers_are_not_a_size() {
        let e = entry("crw-rw-rw- 1 root root 1, 3 Mar  1 10:00 null");
        assert_eq!(e.kind, EntryKind::Other);
        assert_eq!(e.size, None);
        assert_eq!(e.name, b"null");
        assert_eq!(e.owner.as_deref(), Some(&b"root"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"root"[..]));
    }

    #[test]
    fn date_variants() {
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 5 Jan 12:30 dm").modified,
            date(None, 1, 5, time(12, 30))
        );
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 05 Jan 2023 dmy").modified,
            date(Some(2023), 1, 5, None)
        );
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 2023-01-05 12:30 iso").modified,
            date(Some(2023), 1, 5, time(12, 30))
        );
        assert_eq!(
            entry("-rw-r--r-- 1 u g 5 JAN 5 12:30 upper").modified,
            date(None, 1, 5, time(12, 30))
        );
        let full = entry("-rw-r--r-- 1 u g 5 Jan  5 12:30:45 2023 full");
        assert_eq!(full.name, b"full");
        assert_eq!(
            full.modified,
            date(
                Some(2023),
                1,
                5,
                Some(TimeOfDay {
                    hour: 12,
                    minute: 30,
                    second: Some(45)
                })
            )
        );
    }

    #[test]
    fn permission_bits() {
        let mode = |perms: &str| parse_permissions(perms.as_bytes()).map(|(_, mode)| mode);
        assert_eq!(mode("-rwxrwxrwx"), Some(0o777));
        assert_eq!(mode("----------"), Some(0));
        assert_eq!(mode("-rwsr-xr-x"), Some(0o4755));
        assert_eq!(mode("-rwSr--r--"), Some(0o4644));
        assert_eq!(mode("-rwxr-sr-x"), Some(0o2755));
        assert_eq!(mode("drwxrwxrwt"), Some(0o1777));
        assert_eq!(mode("drwxrwx--T"), Some(0o1770));
        assert_eq!(mode("-rw-r--r--+"), Some(0o644));
        assert_eq!(mode("-rw-r--r--."), Some(0o644));
        assert_eq!(mode("-rw-r--r--@"), Some(0o644));
    }

    #[test]
    fn invalid_permissions_are_rejected() {
        for perms in [
            "",
            "-",
            "-rw-r--r-",
            "xrw-r--r--",
            "-rw-r--r--++",
            "-wr-r--r--",
            "-rwtr--r--",
            "-rw-r--r-s",
            "-rw?r--r--",
        ] {
            assert!(parse_permissions(perms.as_bytes()).is_none(), "{perms:?}");
        }
    }

    #[test]
    fn lines_that_are_not_listings_are_rejected() {
        for line in [
            "-rw-r--r--",
            "-rw-r--r-- 1 u g 5 Jan  5 12:30",
            "-rw-r--r-- 1 u g 5 Jan  5 12:30   ",
            "-rw-r--r-- 1 u g five Jan  5 12:30 name",
            "-rw-r--r-- 1 u g 5 Foo  5 12:30 name",
            "-rw-r--r-- 1 u g 5 Jan 32 12:30 name",
            "-rw-r--r-- 1 u g 5 Jan  5 25:00 name",
            "-rw-r--r-- 1 u g 5 Jan  5 1850 name",
        ] {
            assert!(parse(line.as_bytes()).is_none(), "{line:?}");
        }
    }

    #[test]
    fn non_utf8_names_are_kept_byte_for_byte() {
        let mut line = b"-rw-r--r-- 1 u g 5 Jan  5 12:30 ".to_vec();
        line.extend_from_slice(b"\xcf\xf0\xe8\xe2\xe5\xf2.txt");
        assert_eq!(parse(&line).unwrap().name, b"\xcf\xf0\xe8\xe2\xe5\xf2.txt");
    }

    #[test]
    fn date_search_is_bounded() {
        // A date-looking sequence far into the line is part of nothing we understand.
        let line = "-rw-r--r-- a b c d e f g h i j k l m 5 Jan  5 12:30 name";
        assert!(parse(line.as_bytes()).is_none());
    }
}
