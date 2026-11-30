// SPDX-License-Identifier: GPL-3.0-or-later

//! The passwords of `Sites.dat`.
//!
//! FlashFXP does not encrypt them: it scrambles them with a key that is the
//! same in every installation and has been public for many years. Anyone
//! holding the file reads the passwords. That is why an import moves them
//! into LightFXP's vault at once, and why the copy of FlashFXP's files is
//! best deleted afterwards.
//!
//! The scheme, as published: the field is hexadecimal; the first byte is a
//! seed; each following byte, combined with the key by XOR, minus the byte before
//! it, is a character of the password, with 255 added where the
//! difference would be negative.

/// The key, the same for everyone.
const KEY: &[u8] = b"yA36zA48dEhfrvghGRg57h5UlDv3";

/// The longest field read: no password is this long.
const MAX_HEX: usize = 4096;

/// Why a password could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PasswordError {
    /// The field is not hexadecimal.
    #[error("the stored password is not in FlashFXP's format")]
    NotHex,
    /// The field is too long to be a password.
    #[error("the stored password is too long to be one")]
    TooLong,
}

fn key_at(index: usize) -> u8 {
    KEY.get(index % KEY.len()).copied().unwrap_or(0)
}

/// Reads the password of a `pass` field. An empty field is an empty password.
pub fn decode(field: &str) -> Result<String, PasswordError> {
    let field = field.trim();
    if field.len() > MAX_HEX {
        return Err(PasswordError::TooLong);
    }
    if !field.len().is_multiple_of(2) || !field.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PasswordError::NotHex);
    }
    let bytes: Vec<u8> = (0..field.len() / 2)
        .filter_map(|index| field.get(index * 2..index * 2 + 2))
        .filter_map(|pair| u8::from_str_radix(pair, 16).ok())
        .collect();
    let plain: Vec<u8> = bytes
        .iter()
        .zip(bytes.iter().skip(1))
        .enumerate()
        .map(|(index, (previous, current))| {
            let (previous, current) = (i32::from(*previous), i32::from(*current));
            let mut value = (current ^ i32::from(key_at(index))) - previous;
            if value < 0 {
                value += 255;
            }
            u8::try_from(value).unwrap_or(b'?')
        })
        .collect();
    // FlashFXP is a Windows program: what is not UTF-8 is Latin-1.
    Ok(match String::from_utf8(plain) {
        Ok(text) => text,
        Err(error) => error
            .into_bytes()
            .iter()
            .map(|byte| char::from(*byte))
            .collect(),
    })
}

/// Writes a password the way FlashFXP does, from a seed byte. The inverse
/// of [`decode`]: it exists so that the reader can be tried on files made
/// for the purpose.
#[must_use]
pub fn encode(password: &str, seed: u8) -> String {
    use std::fmt::Write as _;
    let mut bytes = vec![seed];
    for (index, character) in password.bytes().enumerate() {
        let previous = i32::from(bytes.last().copied().unwrap_or(seed));
        let mut value = i32::from(character) + previous;
        if value > 255 {
            value -= 255;
        }
        bytes.push(u8::try_from(value).unwrap_or(0) ^ key_at(index));
    }
    bytes.iter().fold(String::new(), |mut field, byte| {
        let _ = write!(field, "{byte:02X}");
        field
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_procedure_step_by_step() {
        // Worked by hand from the published code: seed 0x10, then for "ab",
        // each character added to the byte stored before it:
        //   'a' (0x61) + 0x10 = 0x71, XOR 'y' (0x79) = 0x08
        //   'b' (0x62) + 0x08 = 0x6A, XOR 'A' (0x41) = 0x2B
        assert_eq!(encode("ab", 0x10), "10082B");
        assert_eq!(decode("10082B").unwrap(), "ab");
        assert_eq!(decode(" 10082b ").unwrap(), "ab");
        // Where the sum passes 255 it wraps by 255, as published:
        //   '~' (0x7E) + 0xF0 = 0x16E, less 0xFF = 0x6F, XOR 'y' = 0x16
        assert_eq!(encode("~", 0xF0), "F016");
        assert_eq!(decode("F016").unwrap(), "~");
        assert_eq!(
            decode("10").unwrap(),
            "",
            "a seed alone is an empty password"
        );
        assert_eq!(decode("").unwrap(), "");
    }

    #[test]
    fn every_password_comes_back_whatever_the_seed() {
        let passwords = [
            "",
            "a",
            "hunter2",
            "correct horse battery staple",
            "exactly-twenty-eight-chars!!",
            "longer than the key, which is twenty-eight characters long, by a good deal",
            "~~~~~~~~~~~~",
            "\u{1}\u{2}",
            "p\u{e4}ssw\u{f6}rd \u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}",
        ];
        for password in passwords {
            for seed in [0u8, 1, 0x10, 0x7F, 0x80, 0xFE, 0xFF] {
                let field = encode(password, seed);
                assert_eq!(
                    decode(&field).as_deref(),
                    Ok(password),
                    "seed {seed:#x}, field {field}"
                );
                assert_eq!(decode(&field.to_lowercase()).as_deref(), Ok(password));
            }
        }
    }

    #[test]
    fn what_is_not_a_password_field_is_said() {
        assert_eq!(decode("xyz"), Err(PasswordError::NotHex));
        assert_eq!(
            decode("ABC"),
            Err(PasswordError::NotHex),
            "an odd number of digits"
        );
        assert_eq!(decode("12 34"), Err(PasswordError::NotHex));
        assert_eq!(decode(&"AB".repeat(3000)), Err(PasswordError::TooLong));
        // Bytes no real file holds still come out as something, never a panic.
        for field in ["00FF00FF00FF", "FFFFFFFF", "0000", "80FF7F01"] {
            assert!(decode(field).is_ok(), "{field}");
        }
    }
}
