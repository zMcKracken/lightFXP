// SPDX-License-Identifier: GPL-3.0-or-later

//! FTP replies (RFC 959 section 4.2).
//!
//! Replies are kept as raw bytes: servers send file names and messages in
//! whatever encoding they like, and decoding is the session's job. The parser
//! is deliberately lenient about what real servers get wrong (continuation
//! lines with or without the code, a bare `220` with no text) and strict about
//! what would desynchronise the control channel.

use std::borrow::Cow;
use std::fmt;

/// A three-digit reply code in the range 100..=699.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReplyCode(u16);

impl ReplyCode {
    /// Returns the code if it is a valid FTP reply code.
    #[must_use]
    pub const fn new(code: u16) -> Option<Self> {
        if code >= 100 && code <= 699 {
            Some(Self(code))
        } else {
            None
        }
    }

    /// The numeric value.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// The reply class, given by the first digit.
    #[must_use]
    pub const fn class(self) -> ReplyClass {
        match self.0 / 100 {
            1 => ReplyClass::PositivePreliminary,
            2 => ReplyClass::PositiveCompletion,
            3 => ReplyClass::PositiveIntermediate,
            4 => ReplyClass::TransientNegative,
            5 => ReplyClass::PermanentNegative,
            _ => ReplyClass::Protected,
        }
    }
}

impl fmt::Display for ReplyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl PartialEq<u16> for ReplyCode {
    fn eq(&self, other: &u16) -> bool {
        self.0 == *other
    }
}

/// What the first digit of a reply code means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReplyClass {
    /// 1yz: the action started; another reply follows.
    PositivePreliminary,
    /// 2yz: the action completed.
    PositiveCompletion,
    /// 3yz: the command was accepted and needs more information.
    PositiveIntermediate,
    /// 4yz: the action failed, and retrying may work.
    TransientNegative,
    /// 5yz: the action failed.
    PermanentNegative,
    /// 6yz: protected reply (RFC 2228).
    Protected,
}

/// A complete reply: one code and at least one line of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    code: ReplyCode,
    lines: Vec<Vec<u8>>,
}

impl Reply {
    /// The reply code.
    #[must_use]
    pub fn code(&self) -> ReplyCode {
        self.code
    }

    /// The reply class.
    #[must_use]
    pub fn class(&self) -> ReplyClass {
        self.code.class()
    }

    /// The text lines with the `123 ` / `123-` prefixes removed. Never empty.
    #[must_use]
    pub fn lines(&self) -> &[Vec<u8>] {
        &self.lines
    }

    /// Whether the reply spans more than one line.
    #[must_use]
    pub fn is_multiline(&self) -> bool {
        self.lines.len() > 1
    }

    /// The first line of text.
    #[must_use]
    pub fn first_line(&self) -> &[u8] {
        self.lines.first().map_or(&[], Vec::as_slice)
    }

    /// The last line of text, which for a multi-line reply is the terminator line.
    #[must_use]
    pub fn last_line(&self) -> &[u8] {
        self.lines.last().map_or(&[], Vec::as_slice)
    }

    /// The lines between the first and the last: the payload of `FEAT`, `STAT` and `MLST`.
    #[must_use]
    pub fn body_lines(&self) -> &[Vec<u8>] {
        let end = self.lines.len().saturating_sub(1);
        self.lines.get(1..end).unwrap_or(&[])
    }

    /// The whole text, lines joined with `\n`, with invalid UTF-8 replaced.
    #[must_use]
    pub fn text_lossy(&self) -> String {
        let mut text = String::new();
        for (index, line) in self.lines.iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(&String::from_utf8_lossy(line));
        }
        text
    }

    /// True for 2yz.
    #[must_use]
    pub fn is_positive_completion(&self) -> bool {
        self.class() == ReplyClass::PositiveCompletion
    }

    /// True for 1yz.
    #[must_use]
    pub fn is_positive_preliminary(&self) -> bool {
        self.class() == ReplyClass::PositivePreliminary
    }

    /// True for 3yz.
    #[must_use]
    pub fn is_positive_intermediate(&self) -> bool {
        self.class() == ReplyClass::PositiveIntermediate
    }

    /// True for 4yz and 5yz.
    #[must_use]
    pub fn is_negative(&self) -> bool {
        matches!(
            self.class(),
            ReplyClass::TransientNegative | ReplyClass::PermanentNegative
        )
    }
}

/// Why a reply could not be parsed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplyError {
    /// A line arrived that does not start a reply.
    #[error("malformed reply line: {0:?}")]
    Malformed(String),
    /// A multi-line reply has more lines than allowed.
    #[error("reply exceeds the limit of {limit} lines")]
    TooManyLines {
        /// The configured limit.
        limit: usize,
    },
    /// A multi-line reply is larger than allowed.
    #[error("reply exceeds the limit of {limit} bytes")]
    TooManyBytes {
        /// The configured limit.
        limit: usize,
    },
}

/// Size limits for one reply.
///
/// A `STAT -l` listing of a large directory is a single reply, so the defaults
/// are generous; they exist to bound memory against a hostile server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplyLimits {
    /// Maximum number of lines in one reply.
    pub max_lines: usize,
    /// Maximum total bytes of text in one reply.
    pub max_bytes: usize,
}

impl Default for ReplyLimits {
    fn default() -> Self {
        Self {
            max_lines: 500_000,
            max_bytes: 64 * 1024 * 1024,
        }
    }
}

/// Assembles replies from control-channel lines.
#[derive(Debug, Default)]
pub struct ReplyParser {
    limits: ReplyLimits,
    pending: Option<Pending>,
}

#[derive(Debug)]
struct Pending {
    code: ReplyCode,
    lines: Vec<Vec<u8>>,
    bytes: usize,
}

/// How the code is followed on a reply line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Separator {
    /// `123 text` or a bare `123`: the reply ends on this line.
    Final,
    /// `123-text`: more lines follow.
    More,
}

impl ReplyParser {
    /// A parser with the default limits.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A parser with custom limits.
    #[must_use]
    pub fn with_limits(limits: ReplyLimits) -> Self {
        Self {
            limits,
            pending: None,
        }
    }

    /// Whether a multi-line reply has started and not yet ended.
    #[must_use]
    pub fn in_progress(&self) -> bool {
        self.pending.is_some()
    }

    /// Feeds one line without its line terminator.
    ///
    /// Returns a reply when the line completes one. After an error the parser
    /// is back in its initial state.
    pub fn push_line(&mut self, line: &[u8]) -> Result<Option<Reply>, ReplyError> {
        let Some(mut pending) = self.pending.take() else {
            return self.start(line);
        };

        let (text, done) = match split_prefix(line) {
            Some((code, Separator::Final, text)) if code == pending.code => (text, true),
            Some((code, Separator::More, text)) if code == pending.code => (text, false),
            // Anything else inside a multi-line reply is free text, including
            // lines that look like another code: only the opening code ends it.
            _ => (line, false),
        };

        pending.bytes = pending.bytes.saturating_add(text.len());
        if pending.bytes > self.limits.max_bytes {
            return Err(ReplyError::TooManyBytes {
                limit: self.limits.max_bytes,
            });
        }
        if pending.lines.len() >= self.limits.max_lines {
            return Err(ReplyError::TooManyLines {
                limit: self.limits.max_lines,
            });
        }
        pending.lines.push(text.to_vec());

        if done {
            Ok(Some(Reply {
                code: pending.code,
                lines: pending.lines,
            }))
        } else {
            self.pending = Some(pending);
            Ok(None)
        }
    }

    fn start(&mut self, line: &[u8]) -> Result<Option<Reply>, ReplyError> {
        let Some((code, separator, text)) = split_prefix(line) else {
            return Err(ReplyError::Malformed(excerpt(line).into_owned()));
        };
        if text.len() > self.limits.max_bytes {
            return Err(ReplyError::TooManyBytes {
                limit: self.limits.max_bytes,
            });
        }
        match separator {
            Separator::Final => Ok(Some(Reply {
                code,
                lines: vec![text.to_vec()],
            })),
            Separator::More => {
                self.pending = Some(Pending {
                    code,
                    lines: vec![text.to_vec()],
                    bytes: text.len(),
                });
                Ok(None)
            }
        }
    }
}

/// Splits `123 text`, `123-text` or a bare `123` into its parts.
fn split_prefix(line: &[u8]) -> Option<(ReplyCode, Separator, &[u8])> {
    let (digits, rest) = line.split_at_checked(3)?;
    let mut value = 0u16;
    for &byte in digits {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u16::from(byte - b'0');
    }
    let code = ReplyCode::new(value)?;
    match rest.split_first() {
        None => Some((code, Separator::Final, rest)),
        Some((b' ', text)) => Some((code, Separator::Final, text)),
        Some((b'-', text)) => Some((code, Separator::More, text)),
        Some(_) => None,
    }
}

/// A short printable excerpt of a line for error messages.
fn excerpt(line: &[u8]) -> Cow<'_, str> {
    const MAX: usize = 80;
    String::from_utf8_lossy(line.get(..MAX).unwrap_or(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_all(lines: &[&str]) -> Vec<Reply> {
        let mut parser = ReplyParser::new();
        let mut replies = Vec::new();
        for line in lines {
            if let Some(reply) = parser.push_line(line.as_bytes()).unwrap() {
                replies.push(reply);
            }
        }
        assert!(
            !parser.in_progress(),
            "input ended inside a multi-line reply"
        );
        replies
    }

    fn one(lines: &[&str]) -> Reply {
        let mut replies = parse_all(lines);
        assert_eq!(replies.len(), 1, "expected exactly one reply");
        replies.remove(0)
    }

    fn texts(reply: &Reply) -> Vec<String> {
        reply
            .lines()
            .iter()
            .map(|l| String::from_utf8_lossy(l).into_owned())
            .collect()
    }

    #[test]
    fn single_line() {
        let reply = one(&["220 glftpd ready"]);
        assert_eq!(reply.code(), 220);
        assert_eq!(texts(&reply), ["glftpd ready"]);
        assert!(!reply.is_multiline());
        assert!(reply.is_positive_completion());
    }

    #[test]
    fn bare_code_without_text() {
        let reply = one(&["220"]);
        assert_eq!(reply.code(), 220);
        assert_eq!(texts(&reply), [""]);
    }

    #[test]
    fn code_with_trailing_space_only() {
        assert_eq!(texts(&one(&["200 "])), [""]);
    }

    #[test]
    fn multiline_with_code_on_every_line() {
        let reply = one(&[
            "226-Transfer complete",
            "226-  1 file, 4 MiB",
            "226 Closing",
        ]);
        assert_eq!(reply.code(), 226);
        assert_eq!(
            texts(&reply),
            ["Transfer complete", "  1 file, 4 MiB", "Closing"]
        );
        assert_eq!(reply.body_lines().len(), 1);
    }

    #[test]
    fn multiline_with_bare_continuation_lines() {
        let reply = one(&["211-Features:", " MDTM", " REST STREAM", " PRET", "211 End"]);
        assert_eq!(
            texts(&reply),
            ["Features:", " MDTM", " REST STREAM", " PRET", "End"]
        );
        assert_eq!(reply.body_lines().len(), 3);
    }

    #[test]
    fn other_codes_inside_a_multiline_reply_are_text() {
        let reply = one(&[
            "230-Welcome",
            "550 this is not the end",
            "421-nor this",
            "230 Logged in",
        ]);
        assert_eq!(
            texts(&reply),
            [
                "Welcome",
                "550 this is not the end",
                "421-nor this",
                "Logged in"
            ]
        );
    }

    #[test]
    fn indented_terminator_lookalike_is_text() {
        let reply = one(&["230-Welcome", " 230 not the end", "230 Logged in"]);
        assert_eq!(reply.lines().len(), 3);
    }

    #[test]
    fn multiline_ended_by_bare_code() {
        let reply = one(&[
            "213-status",
            "drwxr-xr-x 2 a b 4096 Jan  1 00:00 dir",
            "213",
        ]);
        assert_eq!(reply.lines().len(), 3);
        assert_eq!(reply.last_line(), b"");
    }

    #[test]
    fn consecutive_replies() {
        let replies = parse_all(&["150 Opening", "226-Done", "226 Bye", "200 OK"]);
        let codes: Vec<u16> = replies.iter().map(|r| r.code().get()).collect();
        assert_eq!(codes, [150, 226, 200]);
    }

    #[test]
    fn non_utf8_text_is_preserved() {
        let mut parser = ReplyParser::new();
        let reply = parser
            .push_line(b"257 \"/\xcf\xf0\xe8\xe2\xe5\xf2\" created")
            .unwrap()
            .unwrap();
        assert_eq!(reply.first_line(), b"\"/\xcf\xf0\xe8\xe2\xe5\xf2\" created");
        assert!(reply.text_lossy().contains('\u{fffd}'));
    }

    #[test]
    fn classes() {
        let class = |code| ReplyCode::new(code).unwrap().class();
        assert_eq!(class(150), ReplyClass::PositivePreliminary);
        assert_eq!(class(226), ReplyClass::PositiveCompletion);
        assert_eq!(class(331), ReplyClass::PositiveIntermediate);
        assert_eq!(class(425), ReplyClass::TransientNegative);
        assert_eq!(class(553), ReplyClass::PermanentNegative);
        assert_eq!(class(631), ReplyClass::Protected);
    }

    #[test]
    fn code_range() {
        assert!(ReplyCode::new(99).is_none());
        assert!(ReplyCode::new(100).is_some());
        assert!(ReplyCode::new(699).is_some());
        assert!(ReplyCode::new(700).is_none());
    }

    #[test]
    fn malformed_first_lines_are_rejected() {
        for line in [
            "", "22", "abc text", "2x0 text", "220text", "099 text", "700 text", "12345",
        ] {
            let mut parser = ReplyParser::new();
            assert!(
                matches!(
                    parser.push_line(line.as_bytes()),
                    Err(ReplyError::Malformed(_))
                ),
                "{line:?} should be malformed"
            );
            assert!(!parser.in_progress());
        }
    }

    #[test]
    fn malformed_excerpt_is_bounded() {
        let mut parser = ReplyParser::new();
        let Err(ReplyError::Malformed(excerpt)) = parser.push_line(&[b'x'; 5000]) else {
            panic!("expected a malformed error");
        };
        assert_eq!(excerpt.len(), 80);
    }

    #[test]
    fn parser_recovers_after_a_malformed_line() {
        let mut parser = ReplyParser::new();
        assert!(parser.push_line(b"garbage").is_err());
        assert_eq!(parser.push_line(b"200 OK").unwrap().unwrap().code(), 200);
    }

    #[test]
    fn line_limit_is_enforced_and_resets_the_parser() {
        let mut parser = ReplyParser::with_limits(ReplyLimits {
            max_lines: 3,
            max_bytes: 1000,
        });
        assert_eq!(parser.push_line(b"211-a").unwrap(), None);
        assert_eq!(parser.push_line(b" b").unwrap(), None);
        assert_eq!(parser.push_line(b" c").unwrap(), None);
        assert_eq!(
            parser.push_line(b" d"),
            Err(ReplyError::TooManyLines { limit: 3 })
        );
        assert!(!parser.in_progress());
    }

    #[test]
    fn exactly_the_line_limit_is_accepted() {
        let mut parser = ReplyParser::with_limits(ReplyLimits {
            max_lines: 3,
            max_bytes: 1000,
        });
        assert_eq!(parser.push_line(b"211-a").unwrap(), None);
        assert_eq!(parser.push_line(b" b").unwrap(), None);
        assert_eq!(
            parser.push_line(b"211 c").unwrap().unwrap().lines().len(),
            3
        );
    }

    #[test]
    fn byte_limit_is_enforced() {
        let mut parser = ReplyParser::with_limits(ReplyLimits {
            max_lines: 100,
            max_bytes: 10,
        });
        assert_eq!(parser.push_line(b"211-12345").unwrap(), None);
        assert_eq!(
            parser.push_line(b"123456"),
            Err(ReplyError::TooManyBytes { limit: 10 })
        );
        assert!(!parser.in_progress());

        let mut parser = ReplyParser::with_limits(ReplyLimits {
            max_lines: 100,
            max_bytes: 10,
        });
        assert_eq!(
            parser.push_line(b"200 this single line is too long"),
            Err(ReplyError::TooManyBytes { limit: 10 })
        );
    }

    #[test]
    fn body_lines_of_short_replies_are_empty() {
        assert_eq!(one(&["200 OK"]).body_lines(), [] as [Vec<u8>; 0]);
        assert_eq!(one(&["211-a", "211 b"]).body_lines(), [] as [Vec<u8>; 0]);
    }
}
