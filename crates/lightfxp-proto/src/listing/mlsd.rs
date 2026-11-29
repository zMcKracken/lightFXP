// SPDX-License-Identifier: GPL-3.0-or-later

//! `MLSD` and `MLST` lines (RFC 3659 section 7).
//!
//! ```text
//! type=file;size=4096;modify=20261129182824;UNIX.mode=0644; file name.bin
//! ```
//!
//! Facts are `name=value;` pairs, fact names are case-insensitive, and the
//! entry name is everything after the single space that ends the facts, so
//! names with leading or trailing spaces survive, unlike in `LIST` output.

use super::{Entry, EntryKind, ListingTime, TimeOfDay, parse_small, parse_u64};

/// The result of reading one `MLSD` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MlsdLine {
    /// An entry of the listed directory.
    Entry(Entry),
    /// The listed directory itself (`type=cdir`) or its parent (`type=pdir`).
    SelfOrParent,
    /// Not a valid `MLSD` line.
    Unrecognised,
}

/// Reads one line of `MLSD` output.
///
/// For the body line of an `MLST` reply, strip its single leading space first.
#[must_use]
pub fn parse_mlsd_line(line: &[u8]) -> MlsdLine {
    let Some(space) = line.iter().position(|&byte| byte == b' ') else {
        return MlsdLine::Unrecognised;
    };
    let (Some(facts), Some(name)) = (line.get(..space), line.get(space + 1..)) else {
        return MlsdLine::Unrecognised;
    };
    if name.is_empty() {
        return MlsdLine::Unrecognised;
    }

    let mut entry = Entry::new(name.to_vec(), EntryKind::Other);
    for fact in facts
        .split(|&byte| byte == b';')
        .filter(|fact| !fact.is_empty())
    {
        let Some(equals) = fact.iter().position(|&byte| byte == b'=') else {
            return MlsdLine::Unrecognised;
        };
        let (Some(key), Some(value)) = (fact.get(..equals), fact.get(equals + 1..)) else {
            return MlsdLine::Unrecognised;
        };
        match key.to_ascii_lowercase().as_slice() {
            b"type" => match parse_type(value) {
                Type::Kind(kind) => entry.kind = kind,
                Type::Link(target) => {
                    entry.kind = EntryKind::Symlink;
                    entry.link_target = target;
                }
                Type::SelfOrParent => return MlsdLine::SelfOrParent,
            },
            b"size" => entry.size = parse_u64(value),
            b"modify" => entry.modified = parse_timestamp(value),
            b"unix.mode" => entry.mode = parse_octal_mode(value),
            b"unix.owner" | b"unix.ownername" => entry.owner = Some(value.to_vec()),
            b"unix.group" | b"unix.groupname" => entry.group = Some(value.to_vec()),
            // Numeric ids are a fallback for servers that send no names.
            b"unix.uid" if entry.owner.is_none() => entry.owner = Some(value.to_vec()),
            b"unix.gid" if entry.group.is_none() => entry.group = Some(value.to_vec()),
            _ => {}
        }
    }
    MlsdLine::Entry(entry)
}

enum Type {
    Kind(EntryKind),
    Link(Option<Vec<u8>>),
    SelfOrParent,
}

fn parse_type(value: &[u8]) -> Type {
    let lower = value.to_ascii_lowercase();
    match lower.as_slice() {
        b"file" => Type::Kind(EntryKind::File),
        b"dir" => Type::Kind(EntryKind::Directory),
        b"cdir" | b"pdir" => Type::SelfOrParent,
        b"os.unix=symlink" | b"os.unix=slink" => Type::Link(None),
        _ => {
            // `OS.unix=slink:/target`, as sent by ProFTPD and Pure-FTPd.
            const PREFIX: &[u8] = b"os.unix=slink:";
            if lower.starts_with(PREFIX) {
                Type::Link(
                    value
                        .get(PREFIX.len()..)
                        .filter(|target| !target.is_empty())
                        .map(<[u8]>::to_vec),
                )
            } else {
                Type::Kind(EntryKind::Other)
            }
        }
    }
}

/// Reads a `YYYYMMDDHHMMSS` time with an optional fraction, as used by the
/// `modify` fact and by the reply to `MDTM`. Such times are always UTC.
#[must_use]
pub fn parse_timestamp(value: &[u8]) -> Option<ListingTime> {
    let digits = match value.iter().position(|&byte| byte == b'.') {
        Some(dot) => value.get(..dot)?,
        None => value,
    };
    if digits.len() != 14 {
        return None;
    }
    let field = |range: std::ops::Range<usize>| digits.get(range);
    let year = parse_small::<u16>(field(0..4)?, 4)?;
    let month = parse_small::<u8>(field(4..6)?, 2)?;
    let day = parse_small::<u8>(field(6..8)?, 2)?;
    let time = TimeOfDay {
        hour: parse_small::<u8>(field(8..10)?, 2)?,
        minute: parse_small::<u8>(field(10..12)?, 2)?,
        second: Some(parse_small::<u8>(field(12..14)?, 2)?),
    };
    ListingTime::new(Some(year), month, day, Some(time), true)
}

/// `0644`, `644` or `100644`: only the permission bits are kept.
fn parse_octal_mode(value: &[u8]) -> Option<u16> {
    if value.is_empty() || value.len() > 7 {
        return None;
    }
    let mode = value.iter().try_fold(0u32, |acc, &byte| {
        matches!(byte, b'0'..=b'7').then(|| acc * 8 + u32::from(byte - b'0'))
    })?;
    u16::try_from(mode & 0o7777).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(line: &str) -> Entry {
        match parse_mlsd_line(line.as_bytes()) {
            MlsdLine::Entry(entry) => entry,
            other => panic!("{line:?} parsed as {other:?}"),
        }
    }

    #[test]
    fn file_with_common_facts() {
        let e = entry(
            "type=file;size=4096;modify=20261129182824;UNIX.mode=0644;UNIX.owner=tester;UNIX.group=users; file.bin",
        );
        assert_eq!(e.name, b"file.bin");
        assert_eq!(e.kind, EntryKind::File);
        assert_eq!(e.size, Some(4096));
        assert_eq!(e.mode, Some(0o644));
        assert_eq!(e.owner.as_deref(), Some(&b"tester"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"users"[..]));
        let modified = e.modified.unwrap();
        assert!(modified.utc);
        assert_eq!(
            (modified.year, modified.month, modified.day),
            (Some(2026), 11, 29)
        );
        assert_eq!(
            modified.time,
            Some(TimeOfDay {
                hour: 18,
                minute: 28,
                second: Some(24)
            })
        );
    }

    #[test]
    fn directory() {
        let e = entry("type=dir;modify=20230105000000;perm=flcdmpe; sub dir");
        assert_eq!(e.kind, EntryKind::Directory);
        assert_eq!(e.name, b"sub dir");
        assert_eq!(e.size, None);
    }

    #[test]
    fn current_and_parent_directories_are_flagged() {
        assert_eq!(
            parse_mlsd_line(b"type=cdir;modify=20230105000000; /pub"),
            MlsdLine::SelfOrParent
        );
        assert_eq!(
            parse_mlsd_line(b"Type=PDIR;modify=20230105000000; /"),
            MlsdLine::SelfOrParent
        );
    }

    #[test]
    fn fact_names_and_types_are_case_insensitive() {
        let e = entry("Type=File;SIZE=10;Modify=20230105123000.123; x");
        assert_eq!(e.kind, EntryKind::File);
        assert_eq!(e.size, Some(10));
        assert_eq!(e.modified.unwrap().time.unwrap().second, Some(0));
    }

    #[test]
    fn names_keep_their_spaces() {
        assert_eq!(entry("type=file;  leading").name, b" leading");
        assert_eq!(entry("type=file; trailing  ").name, b"trailing  ");
        assert_eq!(entry("type=file; a; b=c d").name, b"a; b=c d");
    }

    #[test]
    fn no_facts_at_all() {
        let e = entry(" just-a-name");
        assert_eq!(e.name, b"just-a-name");
        assert_eq!(e.kind, EntryKind::Other);
    }

    #[test]
    fn symlinks() {
        let with_target = entry("type=OS.unix=slink:/real/Path;size=4; link");
        assert_eq!(with_target.kind, EntryKind::Symlink);
        assert_eq!(with_target.link_target.as_deref(), Some(&b"/real/Path"[..]));
        assert_eq!(with_target.size, Some(4));

        let without = entry("type=OS.unix=symlink; link");
        assert_eq!(without.kind, EntryKind::Symlink);
        assert_eq!(without.link_target, None);

        assert_eq!(entry("type=OS.unix=slink:; link").link_target, None);
    }

    #[test]
    fn unknown_types_and_facts_are_tolerated() {
        let e = entry("type=OS.unix=chr-1/3;unique=801U4;x.custom=1; null");
        assert_eq!(e.kind, EntryKind::Other);
        assert_eq!(e.name, b"null");
    }

    #[test]
    fn numeric_ids_do_not_override_names() {
        let e = entry("unix.owner=alice;unix.uid=1000;unix.gid=100;unix.group=staff;type=file; f");
        assert_eq!(e.owner.as_deref(), Some(&b"alice"[..]));
        assert_eq!(e.group.as_deref(), Some(&b"staff"[..]));
        let ids_only = entry("type=file;unix.uid=1000;unix.gid=100; f");
        assert_eq!(ids_only.owner.as_deref(), Some(&b"1000"[..]));
        assert_eq!(ids_only.group.as_deref(), Some(&b"100"[..]));
    }

    #[test]
    fn modes() {
        assert_eq!(parse_octal_mode(b"0755"), Some(0o755));
        assert_eq!(parse_octal_mode(b"755"), Some(0o755));
        assert_eq!(parse_octal_mode(b"100644"), Some(0o644));
        assert_eq!(parse_octal_mode(b"4755"), Some(0o4755));
        assert_eq!(parse_octal_mode(b"0789"), None);
        assert_eq!(parse_octal_mode(b""), None);
        assert_eq!(parse_octal_mode(b"77777777"), None);
    }

    #[test]
    fn bad_values_are_dropped_without_rejecting_the_line() {
        let e = entry("type=file;size=abc;modify=2023;unix.mode=rwx; f");
        assert_eq!(e.size, None);
        assert_eq!(e.modified, None);
        assert_eq!(e.mode, None);
        assert_eq!(entry("type=file;modify=20231345000000; f").modified, None);
    }

    #[test]
    fn invalid_lines() {
        for line in [
            "",
            "type=file;size=1;",
            "type=file;size=1; ",
            "nospace",
            "type=file;broken; name",
        ] {
            assert_eq!(
                parse_mlsd_line(line.as_bytes()),
                MlsdLine::Unrecognised,
                "{line:?}"
            );
        }
    }

    #[test]
    fn non_utf8_names_are_kept_byte_for_byte() {
        let mut line = b"type=file; ".to_vec();
        line.extend_from_slice(b"\xff\xfe.bin");
        assert_eq!(entry_bytes(&line).name, b"\xff\xfe.bin");
    }

    fn entry_bytes(line: &[u8]) -> Entry {
        match parse_mlsd_line(line) {
            MlsdLine::Entry(entry) => entry,
            other => panic!("parsed as {other:?}"),
        }
    }
}
