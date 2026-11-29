// SPDX-License-Identifier: GPL-3.0-or-later

//! Data-connection addresses: parsing `227` and `229` replies, building `PORT` and `EPRT`.
//!
//! The functions here only parse and format. Whether an address may be used is
//! a policy decision made by the session: a server can answer `PASV` with any
//! address it likes, and connecting to it blindly lets the server point the
//! client at third parties.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use crate::reply::Reply;

/// Why a passive-mode reply could not be understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DataAddrError {
    /// The `227` reply contains no `h1,h2,h3,h4,p1,p2` group.
    #[error("no host and port found in the passive mode reply")]
    NoAddress,
    /// The reply names port 0.
    #[error("the passive mode reply names port 0")]
    ZeroPort,
    /// The `229` reply is not of the form `(<d><d><d>port<d>)`.
    #[error("malformed extended passive mode reply")]
    MalformedEpsv,
}

/// Parses the text of a `227` reply, as sent in answer to `PASV` or `CPSV`.
///
/// RFC 959 does not fix the wording, so the first group of six comma-separated
/// numbers found anywhere in the text is taken, with or without parentheses.
///
/// The address is returned as sent. Servers behind NAT often send a private
/// address, and some send `0.0.0.0` to mean "the address you are already
/// connected to"; the caller decides what to do with either.
pub fn parse_pasv(text: &[u8]) -> Result<SocketAddrV4, DataAddrError> {
    let mut previous_was_digit = false;
    for (index, &byte) in text.iter().enumerate() {
        let is_digit = byte.is_ascii_digit();
        if is_digit
            && !previous_was_digit
            && let Some([h1, h2, h3, h4, p1, p2]) = text.get(index..).and_then(six_numbers)
        {
            let port = u16::from_be_bytes([p1, p2]);
            if port == 0 {
                return Err(DataAddrError::ZeroPort);
            }
            return Ok(SocketAddrV4::new(Ipv4Addr::new(h1, h2, h3, h4), port));
        }
        previous_was_digit = is_digit;
    }
    Err(DataAddrError::NoAddress)
}

/// Finds the address in a whole `227` reply.
///
/// Some servers answer on several lines and put the address on the last one
/// (DrFTPD: `227- Using slave1 for upcoming transfer` then `227 Entering
/// Passive Mode (...)`), so the lines are searched from the last to the first.
pub fn pasv_from_reply(reply: &Reply) -> Result<SocketAddrV4, DataAddrError> {
    last_match(reply, parse_pasv, DataAddrError::NoAddress)
}

/// Finds the port in a whole `229` reply, searching from the last line.
pub fn epsv_from_reply(reply: &Reply) -> Result<u16, DataAddrError> {
    last_match(reply, parse_epsv, DataAddrError::MalformedEpsv)
}

fn last_match<T>(
    reply: &Reply,
    parse: impl Fn(&[u8]) -> Result<T, DataAddrError>,
    not_found: DataAddrError,
) -> Result<T, DataAddrError> {
    let mut failure = not_found;
    for line in reply.lines().iter().rev() {
        match parse(line) {
            Ok(value) => return Ok(value),
            // A port of zero is a more specific complaint than "nothing found".
            Err(DataAddrError::ZeroPort) => failure = DataAddrError::ZeroPort,
            Err(_) => {}
        }
    }
    Err(failure)
}

/// Reads six comma-separated numbers in 0..=255 from the start of `input`.
fn six_numbers(mut input: &[u8]) -> Option<[u8; 6]> {
    let mut numbers = [0u8; 6];
    for (index, slot) in numbers.iter_mut().enumerate() {
        if index > 0 {
            input = input.strip_prefix(b",")?;
            input = input.trim_ascii_start();
        }
        let digits = input
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 || digits > 3 {
            return None;
        }
        let (number, rest) = input.split_at_checked(digits)?;
        let value = number
            .iter()
            .fold(0u16, |acc, &byte| acc * 10 + u16::from(byte - b'0'));
        *slot = u8::try_from(value).ok()?;
        input = rest;
    }
    Some(numbers)
}

/// Parses the text of a `229` reply to `EPSV` and returns the port.
///
/// RFC 2428: `229 Entering Extended Passive Mode (|||6446|)`. The delimiter may
/// be any printable character. The network address is always that of the
/// control connection, so the protocol and address fields are ignored even
/// when a server fills them in.
pub fn parse_epsv(text: &[u8]) -> Result<u16, DataAddrError> {
    let open = text
        .iter()
        .position(|&b| b == b'(')
        .ok_or(DataAddrError::MalformedEpsv)?;
    let close = text
        .iter()
        .rposition(|&b| b == b')')
        .ok_or(DataAddrError::MalformedEpsv)?;
    let inner = text
        .get(open + 1..close)
        .ok_or(DataAddrError::MalformedEpsv)?;

    let (&delimiter, _) = inner.split_first().ok_or(DataAddrError::MalformedEpsv)?;
    if !delimiter.is_ascii_graphic() || delimiter.is_ascii_digit() {
        return Err(DataAddrError::MalformedEpsv);
    }

    let mut fields = inner.split(|&b| b == delimiter);
    let (Some(b""), Some(_protocol), Some(_address), Some(port), Some(b""), None) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return Err(DataAddrError::MalformedEpsv);
    };

    if port.is_empty() || port.len() > 5 || !port.iter().all(u8::is_ascii_digit) {
        return Err(DataAddrError::MalformedEpsv);
    }
    let value = port
        .iter()
        .fold(0u32, |acc, &byte| acc * 10 + u32::from(byte - b'0'));
    match u16::try_from(value) {
        Ok(0) => Err(DataAddrError::ZeroPort),
        Ok(port) => Ok(port),
        Err(_) => Err(DataAddrError::MalformedEpsv),
    }
}

/// Builds a `PORT` command for an IPv4 address.
///
/// In a site-to-site transfer the address is the one the other server gave in
/// its `227` reply.
#[must_use]
pub fn format_port(addr: SocketAddrV4) -> String {
    let [h1, h2, h3, h4] = addr.ip().octets();
    let [p1, p2] = addr.port().to_be_bytes();
    format!("PORT {h1},{h2},{h3},{h4},{p1},{p2}")
}

/// Builds an `EPRT` command (RFC 2428) for an IPv4 or IPv6 address.
#[must_use]
pub fn format_eprt(addr: SocketAddr) -> String {
    match addr {
        SocketAddr::V4(v4) => format!("EPRT |1|{}|{}|", v4.ip(), v4.port()),
        SocketAddr::V6(v6) => format!("EPRT |2|{}|{}|", v6.ip(), v6.port()),
    }
}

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

    #[test]
    fn multiline_227_as_sent_by_drftpd() {
        // Captured from DrFTPD 4.0.12 in the lab: the data address is the slave's.
        let reply = reply(&[
            "227- Using slave1 for upcoming transfer",
            "227 Entering Passive Mode (10,213,77,32,198,6).",
        ]);
        assert_eq!(pasv_from_reply(&reply), Ok(v4(10, 213, 77, 32, 50694)));
    }

    #[test]
    fn single_line_227_and_229_replies() {
        let pasv = reply(&["227 Entering Passive Mode (10,213,77,11,195,197)"]);
        assert_eq!(pasv_from_reply(&pasv), Ok(v4(10, 213, 77, 11, 50117)));
        let epsv = reply(&["229 Entering Extended Passive Mode (|||50135|)"]);
        assert_eq!(epsv_from_reply(&epsv), Ok(50135));
    }

    #[test]
    fn replies_without_an_address() {
        let none = reply(&["227-first", "227 second"]);
        assert_eq!(pasv_from_reply(&none), Err(DataAddrError::NoAddress));
        assert_eq!(epsv_from_reply(&none), Err(DataAddrError::MalformedEpsv));
        let zero = reply(&["227-note", "227 Entering Passive Mode (10,0,0,1,0,0)"]);
        assert_eq!(pasv_from_reply(&zero), Err(DataAddrError::ZeroPort));
    }

    #[test]
    fn the_last_address_wins_when_several_lines_carry_one() {
        let reply = reply(&[
            "227-old (1,1,1,1,4,0)",
            "227 Entering Passive Mode (2,2,2,2,8,0)",
        ]);
        assert_eq!(pasv_from_reply(&reply), Ok(v4(2, 2, 2, 2, 2048)));
    }

    fn pasv(text: &str) -> Result<SocketAddrV4, DataAddrError> {
        parse_pasv(text.as_bytes())
    }

    fn v4(a: u8, b: u8, c: u8, d: u8, port: u16) -> SocketAddrV4 {
        SocketAddrV4::new(Ipv4Addr::new(a, b, c, d), port)
    }

    #[test]
    fn pasv_standard_form() {
        assert_eq!(
            pasv("Entering Passive Mode (192,168,1,10,195,80)"),
            Ok(v4(192, 168, 1, 10, 50000))
        );
    }

    #[test]
    fn pasv_wording_variants() {
        let expected = Ok(v4(10, 0, 0, 5, 1025));
        for text in [
            "Entering Passive Mode (10,0,0,5,4,1).",
            "Entering Passive Mode 10,0,0,5,4,1",
            "=10,0,0,5,4,1",
            "Passive mode on (10, 0, 0, 5, 4, 1)",
            "227 Entering Passive Mode (10,0,0,5,4,1)",
            "Entering Passive Mode in 2 seconds (10,0,0,5,4,1)",
            "ok (10,0,0,5,4,1) (1,2,3,4,5,6)",
        ] {
            assert_eq!(pasv(text), expected, "{text:?}");
        }
    }

    #[test]
    fn pasv_unroutable_address_is_returned_as_sent() {
        assert_eq!(
            pasv("Entering Passive Mode (0,0,0,0,39,16)"),
            Ok(v4(0, 0, 0, 0, 10000))
        );
    }

    #[test]
    fn pasv_rejects_incomplete_or_out_of_range_groups() {
        for text in [
            "",
            "Entering Passive Mode",
            "(10,0,0,5,4)",
            "(10,0,0,5,4,)",
            "(256,0,0,5,4,1)",
            "(10,0,0,5,4,1000)",
            "(10.0.0.5,4,1)",
            "(10,,0,5,4,1)",
        ] {
            assert_eq!(pasv(text), Err(DataAddrError::NoAddress), "{text:?}");
        }
    }

    #[test]
    fn pasv_does_not_start_inside_a_longer_number() {
        // "1234" must not be read as "234" or "34" starting a group.
        assert_eq!(pasv("x 1234,0,0,5,4,1"), Err(DataAddrError::NoAddress));
    }

    #[test]
    fn pasv_rejects_port_zero() {
        assert_eq!(pasv("(10,0,0,5,0,0)"), Err(DataAddrError::ZeroPort));
    }

    #[test]
    fn epsv_standard_form() {
        assert_eq!(
            parse_epsv(b"Entering Extended Passive Mode (|||6446|)"),
            Ok(6446)
        );
    }

    #[test]
    fn epsv_other_delimiters_and_filled_fields() {
        assert_eq!(parse_epsv(b"ok (!!!65535!)"), Ok(65535));
        assert_eq!(parse_epsv(b"ok (|1|192.0.2.1|2121|)"), Ok(2121));
        assert_eq!(parse_epsv(b"ok (|2|2001:db8::1|2121|)"), Ok(2121));
    }

    #[test]
    fn epsv_rejects_malformed_replies() {
        for text in [
            "",
            "Entering Extended Passive Mode",
            "(|||6446)",
            "(||6446|)",
            "(||||6446|)",
            "(|||abc|)",
            "(||||)",
            "(|||65536|)",
            "(|||123456|)",
            "(1116446 1)",
            "()",
            ")|||6446|(",
        ] {
            assert_eq!(
                parse_epsv(text.as_bytes()),
                Err(DataAddrError::MalformedEpsv),
                "{text:?}"
            );
        }
    }

    #[test]
    fn epsv_rejects_port_zero() {
        assert_eq!(parse_epsv(b"(|||0|)"), Err(DataAddrError::ZeroPort));
    }

    #[test]
    fn port_command() {
        assert_eq!(
            format_port(v4(192, 168, 1, 10, 50000)),
            "PORT 192,168,1,10,195,80"
        );
        assert_eq!(format_port(v4(10, 0, 0, 1, 21)), "PORT 10,0,0,1,0,21");
    }

    #[test]
    fn port_round_trips_through_pasv() {
        for addr in [
            v4(1, 2, 3, 4, 1),
            v4(255, 255, 255, 255, 65535),
            v4(172, 16, 0, 9, 256),
        ] {
            assert_eq!(parse_pasv(format_port(addr).as_bytes()), Ok(addr));
        }
    }

    #[test]
    fn eprt_command() {
        assert_eq!(
            format_eprt(SocketAddr::V4(v4(192, 0, 2, 1, 2121))),
            "EPRT |1|192.0.2.1|2121|"
        );
        let v6: SocketAddr = "[2001:db8::1]:2121".parse().unwrap();
        assert_eq!(format_eprt(v6), "EPRT |2|2001:db8::1|2121|");
    }
}
