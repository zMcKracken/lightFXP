// SPDX-License-Identifier: GPL-3.0-or-later

//! Property tests: the parsers must never panic on arbitrary bytes, and must
//! read back what a well-behaved server would have written.

use std::net::{Ipv4Addr, SocketAddrV4};

use lightfxp_proto::{
    Entry, EntryKind, Features, LineBuffer, ListLine, MlsdLine, Reply, ReplyParser, dupe_names,
    format_port, parse_epsv, parse_list_line, parse_mlsd_line, parse_pasv,
};
use proptest::prelude::*;

/// Bytes that can appear inside a control-channel line.
fn line_bytes() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(
        any::<u8>().prop_filter("no line breaks", |b| *b != b'\n' && *b != b'\r'),
        0..200,
    )
}

/// Text biased towards the characters listings and replies are made of.
fn listing_like() -> impl Strategy<Value = Vec<u8>> {
    "[-drwxlsStT+.@0-9A-Za-z:,;=<>()| \t]{0,120}".prop_map(String::into_bytes)
}

fn parse_reply(lines: &[Vec<u8>]) -> Option<Reply> {
    let mut parser = ReplyParser::new();
    let mut last = None;
    for line in lines {
        last = parser.push_line(line).ok().flatten();
    }
    last
}

fn list_entry(line: &[u8]) -> Option<Entry> {
    match parse_list_line(line) {
        ListLine::Entry(entry) => Some(entry),
        ListLine::Ignored | ListLine::Unrecognised => None,
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn reply_parser_never_panics(lines in proptest::collection::vec(line_bytes(), 0..40)) {
        let mut parser = ReplyParser::new();
        for line in &lines {
            if let Ok(Some(reply)) = parser.push_line(line) {
                prop_assert!(!parser.in_progress());
                prop_assert!(!reply.lines().is_empty());
                let _ = Features::from_reply(&reply);
                let _ = dupe_names(&reply);
                let _ = reply.text_lossy();
            }
        }
    }

    #[test]
    fn address_parsers_never_panic(arbitrary in line_bytes(), shaped in listing_like()) {
        for input in [&arbitrary, &shaped] {
            let _ = parse_pasv(input);
            let _ = parse_epsv(input);
        }
    }

    #[test]
    fn listing_parsers_never_panic(arbitrary in line_bytes(), shaped in listing_like()) {
        for input in [&arbitrary, &shaped] {
            let _ = parse_list_line(input);
            let _ = parse_mlsd_line(input);
        }
    }

    #[test]
    fn listing_entries_always_have_a_name(shaped in listing_like()) {
        if let Some(entry) = list_entry(&shaped) {
            prop_assert!(!entry.name.is_empty());
        }
        if let MlsdLine::Entry(entry) = parse_mlsd_line(&shaped) {
            prop_assert!(!entry.name.is_empty());
        }
    }

    #[test]
    fn line_buffer_is_independent_of_chunking(
        lines in proptest::collection::vec(line_bytes(), 0..20),
        chunk in 1usize..50,
    ) {
        let mut stream = Vec::new();
        for line in &lines {
            stream.extend_from_slice(line);
            stream.extend_from_slice(b"\r\n");
        }
        let mut buffer = LineBuffer::default();
        let mut got = Vec::new();
        for piece in stream.chunks(chunk) {
            buffer.extend(piece);
            while let Some(line) = buffer.next_line().expect("lines are far below the limit") {
                got.push(line);
            }
        }
        prop_assert_eq!(got, lines);
        prop_assert!(!buffer.has_partial_line());
    }

    #[test]
    fn line_buffer_never_panics(chunks in proptest::collection::vec(proptest::collection::vec(any::<u8>(), 0..64), 0..40)) {
        let mut buffer = LineBuffer::new(32);
        for chunk in &chunks {
            buffer.extend(chunk);
            while let Ok(Some(line)) = buffer.next_line() {
                prop_assert!(line.len() <= 32);
            }
        }
    }

    #[test]
    fn port_round_trips_through_pasv(octets in any::<[u8; 4]>(), port in 1u16..) {
        let addr = SocketAddrV4::new(Ipv4Addr::from(octets), port);
        let command = format_port(addr);
        prop_assert_eq!(parse_pasv(command.as_bytes()), Ok(addr));
        // The same address inside the usual 227 wording.
        let reply = format!("Entering Passive Mode ({})", command.trim_start_matches("PORT "));
        prop_assert_eq!(parse_pasv(reply.as_bytes()), Ok(addr));
    }

    #[test]
    fn epsv_round_trip(port in 1u16..) {
        let reply = format!("Entering Extended Passive Mode (|||{port}|)");
        prop_assert_eq!(parse_epsv(reply.as_bytes()), Ok(port));
    }

    #[test]
    fn multiline_reply_round_trip(
        code in 100u16..=599,
        lines in proptest::collection::vec(line_bytes(), 1..20),
    ) {
        // Written the way glftpd writes them: the code on every line.
        let last = lines.len() - 1;
        let wire: Vec<Vec<u8>> = lines
            .iter()
            .enumerate()
            .map(|(index, text)| {
                let separator = if index == last { ' ' } else { '-' };
                let mut line = format!("{code}{separator}").into_bytes();
                line.extend_from_slice(text);
                line
            })
            .collect();
        let reply = parse_reply(&wire).expect("a well-formed reply parses");
        prop_assert_eq!(reply.code().get(), code);
        prop_assert_eq!(reply.lines(), lines.as_slice());
    }

    #[test]
    fn unix_listing_round_trip(
        name in "[A-Za-z0-9._()\\[\\]-][A-Za-z0-9._()\\[\\] -]{0,40}[A-Za-z0-9._()\\[\\]-]",
        size in any::<u64>(),
        links in 1u32..100_000,
        directory in any::<bool>(),
        month in 0usize..12,
        day in 1u8..=28,
        recent in any::<bool>(),
    ) {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let kind = if directory { 'd' } else { '-' };
        let when = if recent { "12:34".to_owned() } else { " 2021".to_owned() };
        let line = format!(
            "{kind}rwxr-x---   {links} tester   NoGroup  {size:>12} {} {day:>2} {when} {name}",
            MONTHS[month]
        );
        let entry = list_entry(line.as_bytes()).expect("a well-formed line parses");
        prop_assert_eq!(entry.name, name.into_bytes());
        prop_assert_eq!(entry.size, Some(size));
        prop_assert_eq!(entry.links, Some(u64::from(links)));
        prop_assert_eq!(entry.mode, Some(0o750));
        prop_assert_eq!(entry.kind, if directory { EntryKind::Directory } else { EntryKind::File });
        let modified = entry.modified.expect("the line has a date");
        prop_assert_eq!(usize::from(modified.month), month + 1);
        prop_assert_eq!(modified.day, day);
        prop_assert_eq!(modified.year.is_none(), recent);
    }

    #[test]
    fn mlsd_round_trip(
        name in proptest::collection::vec(any::<u8>().prop_filter("no line breaks", |b| *b != b'\n' && *b != b'\r'), 1..80),
        size in any::<u64>(),
        mode in 0u16..0o7777,
    ) {
        let mut line = format!("type=file;size={size};modify=20261129182824;UNIX.mode={mode:04o}; ").into_bytes();
        line.extend_from_slice(&name);
        let MlsdLine::Entry(entry) = parse_mlsd_line(&line) else {
            return Err(TestCaseError::fail("a well-formed line parses"));
        };
        prop_assert_eq!(entry.name, name);
        prop_assert_eq!(entry.size, Some(size));
        prop_assert_eq!(entry.mode, Some(mode));
        prop_assert_eq!(entry.kind, EntryKind::File);
    }
}
