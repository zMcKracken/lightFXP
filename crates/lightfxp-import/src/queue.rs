// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved queues (`.fqf`).
//!
//! One item per line; fields separated by the byte 1: type, direction,
//! source host, target host, source path, target path, size. A host is `-`
//! for this computer; a site is its name after a byte 2, or, in files
//! FlashFXP wrote itself, after a byte 3 and eight hexadecimal digits.

use lightfxp_config::SiteBook;
use lightfxp_engine::queue::{Item, Location, Name, Place, Synchronization, Work};

use crate::ini;

/// One end of a queued transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueSide {
    /// This computer.
    Local,
    /// A site, by the name it has in the Site Manager, groups included.
    Site(String),
}

/// A line of a queue file that is a transfer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueLine {
    /// Whether it is a folder.
    pub folder: bool,
    /// Whether FlashFXP had marked it as failed.
    pub failed: bool,
    /// Where from.
    pub source: QueueSide,
    /// Where to.
    pub target: QueueSide,
    /// The full path at the source.
    pub source_path: String,
    /// The full path at the target.
    pub target_path: String,
    /// The size in bytes, when the file says.
    pub size: Option<u64>,
}

fn side(field: &str) -> Option<QueueSide> {
    if field == "-" {
        return Some(QueueSide::Local);
    }
    let name = if let Some(rest) = field.strip_prefix('\u{2}') {
        rest
    } else {
        // Eight hexadecimal digits of a hash come before the name.
        let rest = field.strip_prefix('\u{3}')?;
        let digits = rest.get(..8)?;
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        rest.get(8..)?
    };
    (!name.is_empty()).then(|| QueueSide::Site(name.to_owned()))
}

/// Reads a queue file. Returns the transfers, and how many lines were left
/// out: actions (FlashFXP's types 2 to 4, whose fields are not documented)
/// and lines that are not in the format.
#[must_use]
pub fn parse(bytes: &[u8]) -> (Vec<QueueLine>, usize) {
    let text = ini::decode(bytes);
    let mut lines = Vec::new();
    let mut left_out = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<&str> = line.split('\u{1}').collect();
        let parsed = (|| {
            let [
                kind,
                direction,
                source,
                target,
                source_path,
                target_path,
                rest @ ..,
            ] = fields.as_slice()
            else {
                return None;
            };
            let folder = match kind.trim() {
                "0" => false,
                "1" => true,
                _ => return None,
            };
            let direction: u32 = direction.trim().parse().ok()?;
            Some(QueueLine {
                folder,
                failed: direction >= 10,
                source: side(source)?,
                target: side(target)?,
                source_path: (*source_path).to_owned(),
                target_path: (*target_path).to_owned(),
                size: rest.first().and_then(|size| size.trim().parse().ok()),
            })
        })();
        match parsed {
            Some(line) if lines.len() < 1_000_000 => lines.push(line),
            _ => left_out += 1,
        }
    }
    (lines, left_out)
}

/// The path of this computer as LightFXP writes it: FlashFXP's are
/// Windows paths, and a queue moved to another system names folders that
/// are not there. They are kept as written, with forward slashes.
fn local_name(path: &str) -> Name {
    Name::from(path.replace('\\', "/").as_str())
}

/// The name of a site in a queue file as the Site Manager shows it.
fn site_parts(name: &str) -> (Vec<String>, String) {
    let mut parts: Vec<String> = name
        .split(|character: char| character.is_control() || character == '\\')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let site = parts.pop().unwrap_or_default();
    (parts, site)
}

/// Turns the lines of a queue file into queue items. A site is looked up
/// in the Site Manager by group and name, so sites are imported first; one
/// that is not there keeps its name, and is returned among the unresolved.
#[must_use]
pub fn to_items(lines: &[QueueLine], book: &SiteBook) -> (Vec<Item>, Vec<String>) {
    let mut unresolved: Vec<String> = Vec::new();
    let mut place = |side: &QueueSide| match side {
        QueueSide::Local => Place::Local,
        QueueSide::Site(name) => {
            let (group, site) = site_parts(name);
            let known = book
                .sites
                .iter()
                .find(|entry| entry.name == site && entry.group == group);
            if let Some(entry) = known {
                Place::Site {
                    key: entry.id.clone(),
                    name: entry.name.clone(),
                }
            } else {
                if !unresolved.contains(&site) {
                    unresolved.push(site.clone());
                }
                Place::Site {
                    key: site.clone(),
                    name: site,
                }
            }
        }
    };
    let items = lines
        .iter()
        .map(|line| {
            let path = |side: &QueueSide, text: &str| match side {
                QueueSide::Local => local_name(text),
                QueueSide::Site(_) => Name::from(text),
            };
            Item::new(Work::Transfer {
                folder: line.folder,
                source: Location {
                    place: place(&line.source),
                    path: path(&line.source, &line.source_path),
                },
                target: Location {
                    place: place(&line.target),
                    path: path(&line.target, &line.target_path),
                },
                size: line.size,
                synchronization: Synchronization::OneWay,
            })
        })
        .collect();
    (items, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(fields: &[&str]) -> String {
        fields.join("\u{1}")
    }

    #[test]
    fn transfers_of_every_shape() {
        let text = [
            line(&[
                "0",
                "0",
                "-",
                "\u{2}My site",
                "C:\\up\\a.bin",
                "/incoming/a.bin",
                "1234",
            ]),
            line(&[
                "1",
                "1",
                "\u{3}1A2B3C4DWork\u{3}Main",
                "-",
                "/pub/Release",
                "D:\\down\\Release",
                "0",
            ]),
            line(&[
                "0", "12", "\u{2}One", "\u{2}Two", "/a/x.r00", "/b/x.r00", "15000000",
            ]),
            line(&["0", "0", "-", "\u{2}NoSize", "C:\\f", "/f"]),
        ]
        .join("\r\n");
        let (lines, left_out) = parse(text.as_bytes());
        assert_eq!(left_out, 0);
        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            QueueLine {
                folder: false,
                failed: false,
                source: QueueSide::Local,
                target: QueueSide::Site("My site".to_owned()),
                source_path: "C:\\up\\a.bin".to_owned(),
                target_path: "/incoming/a.bin".to_owned(),
                size: Some(1234),
            }
        );
        assert!(lines[1].folder);
        assert_eq!(lines[1].source, QueueSide::Site("Work\u{3}Main".to_owned()));
        assert_eq!(lines[1].target, QueueSide::Local);
        assert!(
            lines[2].failed,
            "a direction of ten or more is a failed item"
        );
        assert_eq!(lines[2].size, Some(15_000_000));
        assert_eq!(lines[3].size, None);
    }

    #[test]
    fn what_is_not_a_transfer_is_counted_and_left_out() {
        let text = [
            line(&["2", "0", "\u{2}S", "\u{2}S", "/a", "/b", "0"]),
            line(&["4", "0", "\u{2}S", "-", "SITE WHO", "", "0"]),
            line(&["0", "0", "nameless", "-", "/a", "/b", "0"]),
            line(&["0", "x", "-", "\u{2}S", "/a", "/b", "0"]),
            line(&["0", "0", "-"]),
            line(&["0", "0", "\u{3}zzzzzzzzSite", "-", "/a", "/b", "0"]),
            line(&["0", "0", "\u{2}", "-", "/a", "/b", "0"]),
            "not a queue line at all".to_owned(),
            String::new(),
            line(&["0", "0", "-", "\u{2}Good", "C:\\a", "/a", "1"]),
        ]
        .join("\n");
        let (lines, left_out) = parse(text.as_bytes());
        assert_eq!(lines.len(), 1);
        assert_eq!(left_out, 8, "blank lines are not counted");
        assert!(parse(b"").0.is_empty());
        assert_eq!(parse(&[0xFF; 100]).1, 1);
    }

    #[test]
    fn lines_become_queue_items_tied_to_the_sites_of_the_site_manager() {
        let mut book = SiteBook::new();
        book.add_group(&["Work".to_owned()]).unwrap();
        let mut main = lightfxp_config::SiteEntry::named("Main");
        main.group = vec!["Work".to_owned()];
        main.addresses = vec!["h".to_owned()];
        let main_id = book.add_site(main).unwrap();

        let text = [
            line(&[
                "1",
                "1",
                "\u{3}1A2B3C4DWork\u{3}Main",
                "-",
                "/pub/Release",
                "D:\\down\\Release",
                "0",
            ]),
            line(&[
                "0",
                "0",
                "\u{2}Work\u{3}Main",
                "\u{2}Elsewhere",
                "/a/x.r00",
                "/b/x.r00",
                "7",
            ]),
            line(&["0", "0", "\u{2}Main", "-", "/a", "C:\\a", "1"]),
        ]
        .join("\r\n");
        let (lines, _) = parse(text.as_bytes());
        let (items, unresolved) = to_items(&lines, &book);
        assert_eq!(items.len(), 3);
        let Work::Transfer {
            folder,
            source,
            target,
            ..
        } = &items[0].work
        else {
            panic!("a transfer");
        };
        assert!(*folder);
        assert_eq!(
            source.place,
            Place::Site {
                key: main_id.clone(),
                name: "Main".to_owned()
            }
        );
        assert_eq!(target.place, Place::Local);
        assert_eq!(target.path, Name::from("D:/down/Release"));
        let Work::Transfer { target, size, .. } = &items[1].work else {
            panic!("a transfer");
        };
        assert_eq!(*size, Some(7));
        assert_eq!(
            target.place,
            Place::Site {
                key: "Elsewhere".to_owned(),
                name: "Elsewhere".to_owned()
            }
        );
        // "Main" outside its group is another site, and there is none.
        assert_eq!(unresolved, ["Elsewhere", "Main"]);
    }
}
