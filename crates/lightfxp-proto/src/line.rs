// SPDX-License-Identifier: GPL-3.0-or-later

//! Splitting a byte stream into control-channel lines.

/// Why the stream could not be split into lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LineError {
    /// The server sent more than the allowed number of bytes without a line break.
    ///
    /// The control channel cannot be resynchronised after this; close it.
    #[error("line exceeds the limit of {limit} bytes")]
    TooLong {
        /// The configured limit.
        limit: usize,
    },
}

/// Accumulates bytes read from the control channel and yields complete lines.
///
/// Lines end with `\n`; one preceding `\r` is removed. Lines are returned as
/// raw bytes because their encoding is not known at this level.
#[derive(Debug)]
pub struct LineBuffer {
    buffer: Vec<u8>,
    /// Offset of the first byte not yet returned.
    start: usize,
    /// Offset up to which the unreturned bytes are known to contain no `\n`.
    scanned: usize,
    max_line: usize,
}

impl LineBuffer {
    /// Default maximum line length: far above any real reply line.
    pub const DEFAULT_MAX_LINE: usize = 64 * 1024;

    /// A buffer that rejects lines longer than `max_line` bytes.
    #[must_use]
    pub fn new(max_line: usize) -> Self {
        Self {
            buffer: Vec::new(),
            start: 0,
            scanned: 0,
            max_line,
        }
    }

    /// Appends bytes read from the socket.
    pub fn extend(&mut self, data: &[u8]) {
        if self.start == self.buffer.len() {
            self.buffer.clear();
            self.start = 0;
            self.scanned = 0;
        } else if self.start > self.buffer.len() / 2 {
            self.buffer.drain(..self.start);
            self.scanned -= self.start;
            self.start = 0;
        }
        self.buffer.extend_from_slice(data);
    }

    /// Returns the next complete line, or `None` if more bytes are needed.
    ///
    /// After an error the buffered data is discarded.
    pub fn next_line(&mut self) -> Result<Option<Vec<u8>>, LineError> {
        let unscanned = self.buffer.get(self.scanned..).unwrap_or(&[]);
        let Some(offset) = unscanned.iter().position(|&byte| byte == b'\n') else {
            self.scanned = self.buffer.len();
            // One byte of slack: the pending bytes may end with the `\r` of a
            // line that is exactly at the limit.
            if self.scanned - self.start > self.max_line.saturating_add(1) {
                return Err(self.fail());
            }
            return Ok(None);
        };

        let newline = self.scanned + offset;
        let mut line = self.buffer.get(self.start..newline).unwrap_or(&[]);
        if let Some((b'\r', rest)) = line.split_last() {
            line = rest;
        }
        if line.len() > self.max_line {
            return Err(self.fail());
        }
        let line = line.to_vec();
        self.start = newline + 1;
        self.scanned = self.start;
        Ok(Some(line))
    }

    /// Whether bytes of an incomplete line are buffered.
    #[must_use]
    pub fn has_partial_line(&self) -> bool {
        self.start < self.buffer.len()
    }

    fn fail(&mut self) -> LineError {
        self.buffer.clear();
        self.start = 0;
        self.scanned = 0;
        LineError::TooLong {
            limit: self.max_line,
        }
    }
}

impl Default for LineBuffer {
    fn default() -> Self {
        Self::new(Self::DEFAULT_MAX_LINE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(buffer: &mut LineBuffer) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(line) = buffer.next_line().unwrap() {
            lines.push(String::from_utf8(line).unwrap());
        }
        lines
    }

    #[test]
    fn splits_crlf_and_lf() {
        let mut buffer = LineBuffer::default();
        buffer.extend(b"220 hello\r\n331 pass\n230 ok\r\n");
        assert_eq!(drain(&mut buffer), ["220 hello", "331 pass", "230 ok"]);
        assert!(!buffer.has_partial_line());
    }

    #[test]
    fn keeps_partial_lines_until_completed() {
        let mut buffer = LineBuffer::default();
        buffer.extend(b"220 hel");
        assert_eq!(buffer.next_line().unwrap(), None);
        assert!(buffer.has_partial_line());
        buffer.extend(b"lo\r");
        assert_eq!(buffer.next_line().unwrap(), None);
        buffer.extend(b"\n200");
        assert_eq!(drain(&mut buffer), ["220 hello"]);
        assert!(buffer.has_partial_line());
        buffer.extend(b" ok\n");
        assert_eq!(drain(&mut buffer), ["200 ok"]);
    }

    #[test]
    fn empty_lines_are_returned() {
        let mut buffer = LineBuffer::default();
        buffer.extend(b"\r\n\n220 x\r\n");
        assert_eq!(drain(&mut buffer), ["", "", "220 x"]);
    }

    #[test]
    fn only_one_carriage_return_is_stripped() {
        let mut buffer = LineBuffer::default();
        buffer.extend(b"a\r\r\nb\rc\r\n");
        assert_eq!(drain(&mut buffer), ["a\r", "b\rc"]);
    }

    #[test]
    fn byte_at_a_time() {
        let mut buffer = LineBuffer::default();
        let mut lines = Vec::new();
        for &byte in b"211-Features\r\n MDTM\r\n211 End\r\n" {
            buffer.extend(&[byte]);
            lines.extend(drain(&mut buffer));
        }
        assert_eq!(lines, ["211-Features", " MDTM", "211 End"]);
    }

    #[test]
    fn overlong_line_without_newline_fails() {
        let mut buffer = LineBuffer::new(8);
        buffer.extend(b"12345678");
        assert_eq!(buffer.next_line(), Ok(None));
        buffer.extend(b"9a");
        assert_eq!(buffer.next_line(), Err(LineError::TooLong { limit: 8 }));
        assert!(!buffer.has_partial_line());
    }

    #[test]
    fn line_at_the_limit_split_before_its_carriage_return() {
        let mut buffer = LineBuffer::new(8);
        buffer.extend(b"12345678\r");
        assert_eq!(buffer.next_line(), Ok(None));
        buffer.extend(b"\n");
        assert_eq!(buffer.next_line().unwrap().unwrap(), b"12345678");
    }

    #[test]
    fn overlong_complete_line_fails() {
        let mut buffer = LineBuffer::new(8);
        buffer.extend(b"123456789\r\n");
        assert_eq!(buffer.next_line(), Err(LineError::TooLong { limit: 8 }));
    }

    #[test]
    fn line_of_exactly_the_limit_is_accepted() {
        let mut buffer = LineBuffer::new(8);
        buffer.extend(b"12345678\r\n");
        assert_eq!(buffer.next_line().unwrap().unwrap(), b"12345678");
    }

    #[test]
    fn many_lines_survive_compaction() {
        let mut buffer = LineBuffer::default();
        let mut expected = Vec::new();
        let mut got = Vec::new();
        for index in 0..2000 {
            let line = format!("line number {index}");
            buffer.extend(line.as_bytes());
            buffer.extend(b"\r\n");
            expected.push(line);
            if index % 7 == 0 {
                got.extend(drain(&mut buffer));
            }
        }
        got.extend(drain(&mut buffer));
        assert_eq!(got, expected);
    }
}
