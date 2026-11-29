// SPDX-License-Identifier: GPL-3.0-or-later

//! XDUPE: the glftpd extension that tells a client which files of a release
//! the server already has.
//!
//! After `SITE XDUPE <mode>`, an upload the server rejects as a duplicate is
//! answered with a `553` reply whose lines list the files already present:
//!
//! ```text
//! 553- X-DUPE: release.r00
//! 553- X-DUPE: release.r01
//! 553 release.r00: This file looks like a dupe!
//! ```
//!
//! A client uses the names to drop those files from its queue instead of
//! attempting each upload in turn.

use crate::reply::Reply;

/// The listing mode requested with `SITE XDUPE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XdupeMode {
    /// Several names per line, lines of at most 80 characters, names longer
    /// than 66 characters truncated. Names with spaces cannot be told apart.
    ColumnsTruncated,
    /// One name per line, names longer than 66 characters truncated.
    OnePerLineTruncated,
    /// One name per line, never truncated. The only mode with exact names.
    OnePerLine,
    /// All names on one line of at most 1024 characters; names that do not
    /// fit are left out.
    SingleLine,
}

impl XdupeMode {
    /// The number sent in `SITE XDUPE <n>`.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::ColumnsTruncated => 1,
            Self::OnePerLineTruncated => 2,
            Self::OnePerLine => 3,
            Self::SingleLine => 4,
        }
    }

    /// The command that selects this mode.
    #[must_use]
    pub fn command(self) -> String {
        format!("SITE XDUPE {}", self.number())
    }
}

/// The command that turns XDUPE off.
pub const XDUPE_OFF: &str = "SITE XDUPE 0";

/// Extracts the file names from the `X-DUPE:` lines of a reply.
///
/// Meant for the one-name-per-line modes, [`XdupeMode::OnePerLine`] and
/// [`XdupeMode::OnePerLineTruncated`]. Names are returned as sent; in the
/// truncating mode check them with [`may_be_truncated`] before acting.
#[must_use]
pub fn dupe_names(reply: &Reply) -> Vec<Vec<u8>> {
    const MARKER: &[u8] = b"x-dupe:";
    reply
        .lines()
        .iter()
        .filter_map(|line| {
            let line = line.trim_ascii_start();
            let (marker, name) = line.split_at_checked(MARKER.len())?;
            if !marker.eq_ignore_ascii_case(MARKER) {
                return None;
            }
            let name = name.trim_ascii();
            (!name.is_empty()).then(|| name.to_vec())
        })
        .collect()
}

/// The same as [`dupe_names`], for a reply that is only at hand as text,
/// one line of the reply per line of text.
#[must_use]
pub fn dupe_names_in_text(text: &str) -> Vec<String> {
    const MARKER: &str = "x-dupe:";
    text.lines()
        .filter_map(|line| {
            // A multi-line reply's lines start with the code and a dash.
            let line = line.trim_start();
            let line = line
                .split_once(['-', ' '])
                .filter(|(code, _)| {
                    code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or(line, |(_, rest)| rest)
                .trim_start();
            let (marker, name) = line.split_at_checked(MARKER.len())?;
            let name = name.trim();
            (marker.eq_ignore_ascii_case(MARKER) && !name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

/// Whether a name received in a truncating mode may have been cut short.
///
/// glftpd truncates names longer than 66 characters in modes 1 and 2, so a
/// name of exactly that length may stand for a longer one.
#[must_use]
pub fn may_be_truncated(name: &[u8]) -> bool {
    name.len() >= TRUNCATED_NAME_LENGTH
}

/// The length glftpd cuts names to in the truncating modes.
pub const TRUNCATED_NAME_LENGTH: usize = 66;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reply::ReplyParser;

    fn reply(lines: &[&str]) -> Reply {
        let mut parser = ReplyParser::new();
        let mut result = None;
        for line in lines {
            result = parser.push_line(line.as_bytes()).unwrap();
        }
        result.expect("lines must form one complete reply")
    }

    fn names(lines: &[&str]) -> Vec<String> {
        dupe_names(&reply(lines))
            .iter()
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    }

    #[test]
    fn one_name_per_line() {
        assert_eq!(
            names(&[
                "553- X-DUPE: release.r00",
                "553- X-DUPE: release.r01",
                "553- X-DUPE: release.sfv",
                "553 release.r00: This file looks like a dupe!",
            ]),
            ["release.r00", "release.r01", "release.sfv"]
        );
    }

    #[test]
    fn names_with_spaces_and_padding() {
        assert_eq!(
            names(&["553- X-DUPE: my file.rar   ", "553 dupe"]),
            ["my file.rar"]
        );
    }

    #[test]
    fn marker_is_case_insensitive_and_may_lack_the_code_prefix() {
        assert_eq!(
            names(&["553-start", "x-dupe: a.bin", " X-Dupe:b.bin", "553 end"]),
            ["a.bin", "b.bin"]
        );
    }

    #[test]
    fn replies_without_dupe_lines_give_nothing() {
        assert!(names(&["553 Permission denied"]).is_empty());
        assert!(
            names(&[
                "226-Transfer complete",
                "226 X-DUPE is mentioned but not at the start"
            ])
            .is_empty()
        );
        assert!(names(&["553- X-DUPE:", "553- X-DUPE:   ", "553 dupe"]).is_empty());
    }

    #[test]
    fn glftpd_documentation_examples() {
        // From docs/x-dupe-info.txt in the glftpd 2.17 distribution.
        let mode_2 = dupe_names(&reply(&[
            "553- X-DUPE: nanana01.zip",
            "553- X-DUPE: 01234567890123456789012345678901234567890123456789.zip",
            "553- X-DUPE: 012345678901234567890123456789012345678901234567890123456789012345",
            "553 Error: You have no rights to overwrite in this directory.",
        ]));
        let truncated: Vec<bool> = mode_2.iter().map(|name| may_be_truncated(name)).collect();
        assert_eq!(truncated, [false, false, true]);

        let mode_3 = names(&[
            "553- X-DUPE: nanana07.zip",
            "553- X-DUPE: 01234567890123456789012345678901234567890123456789012345678901234567890123456789.zip",
            "553 Error: You have no rights to overwrite in this directory.",
        ]);
        assert_eq!(mode_3.last().map(String::len), Some(84));

        // The final lines of a dupe reply are not names.
        assert_eq!(
            names(&[
                "553- X-DUPE: blabla.r05",
                "553- blabla.r03: This file looks like a dupe!!",
                "553  It was uploaded by someone ( 0m 41s ago).",
            ]),
            ["blabla.r05"]
        );
    }

    #[test]
    fn mode_commands() {
        assert_eq!(XdupeMode::OnePerLine.command(), "SITE XDUPE 3");
        assert_eq!(XdupeMode::OnePerLineTruncated.command(), "SITE XDUPE 2");
        assert_eq!(XdupeMode::ColumnsTruncated.number(), 1);
        assert_eq!(XdupeMode::SingleLine.number(), 4);
    }

    #[test]
    fn names_from_the_text_of_a_reply() {
        let text = "553- X-DUPE: one.r00\n553- x-dupe: two.r01 \n X-DUPE: three.r02\n553- Something else\n553 file.r00: This file looks like a dupe!";
        assert_eq!(
            dupe_names_in_text(text),
            ["one.r00", "two.r01", "three.r02"]
        );
        assert!(dupe_names_in_text("553 Permission denied").is_empty());
        assert!(dupe_names_in_text("553- X-DUPE:   ").is_empty());
        assert!(dupe_names_in_text("").is_empty());
    }
}
