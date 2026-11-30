// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP's data files are Windows INI files: `[section]` lines, then
//! `name=value` lines. This reader takes whatever it is given and never
//! fails: what is not a section or a setting is passed over.

/// A section: its name, and its settings in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The text between the brackets, as it is: FlashFXP puts control
    /// characters in the names of sites that are in groups.
    pub name: String,
    /// Name and value of each setting. Names are kept as written.
    pub settings: Vec<(String, String)>,
}

impl Section {
    /// The value of a setting, whatever the case of the letters of its name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&str> {
        self.settings
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// The most sections and settings read: bounds on what a hostile file can
/// make this program remember.
const MAX_SECTIONS: usize = 100_000;
const MAX_SETTINGS: usize = 2_000;

/// Text from the bytes of a file written on Windows: UTF-8 (with or
/// without its mark) or UTF-16 with its mark; anything else is read byte
/// for byte as Latin-1, which keeps every name distinct even where an
/// accented letter comes out wrong.
#[must_use]
pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

/// Whether the bytes are an INI file at all: FlashFXP's "Application
/// Password Protection" turns its files into something that has no
/// `[section]` line anywhere.
#[must_use]
pub fn looks_like_ini(bytes: &[u8]) -> bool {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        // An empty file is an INI file with nothing in it.
        return true;
    }
    decode(bytes).lines().any(|line| {
        let line = line.trim();
        line.starts_with('[') && line.ends_with(']') && line.len() > 2
    })
}

/// Reads an INI file.
#[must_use]
pub fn parse(bytes: &[u8]) -> Vec<Section> {
    let text = decode(bytes);
    let mut sections: Vec<Section> = Vec::new();
    for line in text.lines() {
        // Only the line ending and leading blanks are dropped: a value may
        // end in spaces that matter, and a name may hold control characters.
        let line = line.trim_end_matches('\r');
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(name) = trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.trim_end_matches([' ', '\t']).strip_suffix(']'))
        {
            if sections.len() >= MAX_SECTIONS {
                break;
            }
            sections.push(Section {
                name: name.to_owned(),
                settings: Vec::new(),
            });
        } else if trimmed.starts_with(';') || trimmed.starts_with('#') {
            // A comment.
        } else if let (Some((name, value)), Some(section)) =
            (trimmed.split_once('='), sections.last_mut())
            && section.settings.len() < MAX_SETTINGS
        {
            section
                .settings
                .push((name.trim().to_owned(), value.to_owned()));
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_settings() {
        let text = b"; made by hand\r\n[First site]\r\nIP=ftp.example.org\r\nport=21\r\n\r\n\
                     junk without an equals sign\r\n[Second]\r\nuser = me \r\nPASS=\r\nurl=a=b\r\n";
        let sections = parse(text);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, "First site");
        assert_eq!(sections[0].get("ip"), Some("ftp.example.org"));
        assert_eq!(sections[0].get("PORT"), Some("21"));
        assert_eq!(sections[0].get("user"), None);
        assert_eq!(
            sections[1].get("user"),
            Some(" me "),
            "values are kept as written"
        );
        assert_eq!(sections[1].get("pass"), Some(""));
        assert_eq!(
            sections[1].get("url"),
            Some("a=b"),
            "only the first = separates"
        );
    }

    #[test]
    fn settings_before_any_section_and_other_noise_are_passed_over() {
        assert_eq!(
            parse(b"orphan=1\n=\n[]\n[x\nx]\n"),
            [Section {
                name: String::new(),
                settings: Vec::new()
            }]
        );
        assert!(parse(b"").is_empty());
        assert!(parse(&[0xFF; 300]).is_empty());
    }

    #[test]
    fn the_encodings_of_windows() {
        let utf8_marked = [
            &[0xEF, 0xBB, 0xBF][..],
            "[Caf\u{e9}]\nuser=\u{e9}".as_bytes(),
        ]
        .concat();
        assert_eq!(parse(&utf8_marked)[0].name, "Caf\u{e9}");
        let latin1 = b"[Caf\xe9]\nuser=x";
        assert_eq!(parse(latin1)[0].name, "Caf\u{e9}");
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "[Сайт]\r\nIP=h".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let sections = parse(&utf16);
        assert_eq!(sections[0].name, "Сайт");
        assert_eq!(sections[0].get("IP"), Some("h"));
    }

    #[test]
    fn a_file_under_the_application_password_is_told_apart() {
        assert!(looks_like_ini(b"[site]\r\nIP=x\r\n"));
        assert!(looks_like_ini(b""));
        assert!(looks_like_ini(b"  \r\n"));
        let scrambled: Vec<u8> = (0..4096u32)
            .map(|i| (i.wrapping_mul(197) >> 3).to_le_bytes()[0])
            .collect();
        assert!(!looks_like_ini(&scrambled));
        assert!(!looks_like_ini(b"just some text\nwithout sections"));
    }

    #[test]
    fn a_hostile_file_is_bounded() {
        let many = "[s]\n".repeat(MAX_SECTIONS + 50);
        assert_eq!(parse(many.as_bytes()).len(), MAX_SECTIONS);
        let wide = format!("[s]\n{}", "k=v\n".repeat(MAX_SETTINGS + 50));
        assert_eq!(parse(wide.as_bytes())[0].settings.len(), MAX_SETTINGS);
    }
}
