// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "URL Clipboard Monitor": the address of a file on a site,
//! copied anywhere on the computer, is taken up by the program.
//!
//! Two ends. The [`Feed`] is given what the clipboard holds by whoever can
//! read it (the real program does, about once a second, and only while the
//! monitor is on); the [`Watch`] is the application's end, which gets the
//! addresses and nothing else. What is not an address never leaves the
//! feed, and of what the clipboard held only a fingerprint is kept, to
//! tell a new copy from the same one seen again.

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use lightfxp_config::Site;

/// The longest text looked at: an address is never longer.
const LONGEST: usize = 2048;

/// What an address taken up must start with.
const SCHEMES: [&str; 4] = ["ftp://", "ftps://", "ftpes://", "sftp://"];

/// The address in a text that was copied, if the text is one address of a
/// site and nothing else.
#[must_use]
pub fn address_in(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() > LONGEST || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lowered = text.get(..text.len().min(8))?.to_ascii_lowercase();
    if !SCHEMES.iter().any(|scheme| lowered.starts_with(scheme)) {
        return None;
    }
    Site::parse(text).is_ok().then(|| text.to_owned())
}

/// Where an address points: the folder to show, and the file to take from
/// it. An address that ends with a slash, or stops at the host, names a
/// folder alone.
#[must_use]
pub fn folder_and_file(path: &[u8]) -> (Vec<u8>, Option<Vec<u8>>) {
    let rooted = |folder: &[u8]| {
        if folder.is_empty() {
            b"/".to_vec()
        } else {
            folder.to_vec()
        }
    };
    match path.iter().rposition(|byte| *byte == b'/') {
        Some(_) if path.ends_with(b"/") => {
            let folder = path.strip_suffix(b"/").unwrap_or(path);
            (rooted(folder), None)
        }
        Some(slash) => {
            let (folder, name) = path.split_at(slash);
            (rooted(folder), name.get(1..).map(<[u8]>::to_vec))
        }
        None if path.is_empty() => (Vec::new(), None),
        // A name alone: in the folder the site starts in.
        None => (Vec::new(), Some(path.to_vec())),
    }
}

/// The end that is told what the clipboard holds.
#[derive(Debug)]
pub struct Feed {
    wanted: Arc<AtomicBool>,
    addresses: Sender<String>,
    /// The fingerprint of what was seen last, once anything was.
    last: Option<u64>,
}

/// The application's end.
#[derive(Debug)]
pub struct Watch {
    wanted: Arc<AtomicBool>,
    addresses: Receiver<String>,
}

/// A feed and the watch it reports to. The monitor starts off.
#[must_use]
pub fn monitor() -> (Feed, Watch) {
    let wanted = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = channel();
    (
        Feed {
            wanted: wanted.clone(),
            addresses: sender,
            last: None,
        },
        Watch {
            wanted,
            addresses: receiver,
        },
    )
}

fn fingerprint(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Feed {
    /// Whether the clipboard is to be read at all. While it is not, it
    /// must be left alone, and [`Feed::rest`] called instead.
    #[must_use]
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    /// Whether the application is still there to be told.
    #[must_use]
    pub fn listened_to(&self) -> bool {
        Arc::strong_count(&self.wanted) > 1
    }

    /// The monitor is off: what is copied meanwhile is none of its
    /// business, and what is there when it comes back on is not new.
    pub fn rest(&mut self) {
        self.last = None;
    }

    /// What the clipboard holds now; `None` when it holds no text. Returns
    /// whether an address was passed on. The first text seen after a rest
    /// was copied before the monitor was on: it is only taken note of.
    pub fn seen(&mut self, text: Option<&str>) -> bool {
        let now = fingerprint(text.unwrap_or_default().trim());
        let before = self.last.replace(now);
        if before.is_none() || before == Some(now) {
            return false;
        }
        text.and_then(address_in)
            .is_some_and(|address| self.addresses.send(address).is_ok())
    }
}

impl Watch {
    /// Turns the monitor on or off.
    pub fn set_wanted(&self, wanted: bool) {
        self.wanted.store(wanted, Ordering::Relaxed);
    }

    /// The address copied since the last time this was asked; the latest,
    /// if there were several.
    #[must_use]
    pub fn take(&self) -> Option<String> {
        self.addresses.try_iter().last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_text_that_is_one_address_of_a_site_is_taken_up() {
        for address in [
            "ftp://ftp.example.org/pub/file.zip",
            "  ftpes://user@example.org:2121/site/incoming/a.rar\n",
            "FTP://EXAMPLE.ORG/FILE",
            "sftp://example.org/home/user/notes.txt",
            "ftps://example.org/",
            "ftp://[2001:db8::1]/file",
        ] {
            assert_eq!(address_in(address).as_deref(), Some(address.trim()));
        }
        for other in [
            "",
            "hello",
            "https://example.org/file.zip",
            "see ftp://example.org/file",
            "ftp://example.org/a ftp://example.org/b",
            "ftp://example.org/a\nftp://example.org/b",
            "ftp://",
            "ftp:/example.org",
            "ftpx://example.org/file",
            "ftp://example.org/\u{7}",
        ] {
            assert_eq!(address_in(other), None, "{other:?}");
        }
        let long = format!("ftp://example.org/{}", "a".repeat(LONGEST));
        assert_eq!(address_in(&long), None);
        // Letters of more than one byte where the scheme would be.
        assert_eq!(address_in("ùùùùùùùù"), None);
    }

    #[test]
    fn an_address_points_to_a_folder_and_perhaps_a_file_in_it() {
        let parts = |path: &str| {
            let (folder, file) = folder_and_file(path.as_bytes());
            (
                String::from_utf8(folder).unwrap(),
                file.map(|name| String::from_utf8(name).unwrap()),
            )
        };
        assert_eq!(
            parts("/pub/file.zip"),
            ("/pub".into(), Some("file.zip".into()))
        );
        assert_eq!(parts("/file.zip"), ("/".into(), Some("file.zip".into())));
        assert_eq!(parts("/pub/sub/"), ("/pub/sub".into(), None));
        assert_eq!(parts("/"), ("/".into(), None));
        assert_eq!(parts(""), (String::new(), None));
        assert_eq!(parts("file.zip"), (String::new(), Some("file.zip".into())));
        assert_eq!(
            parts("pub/file.zip"),
            ("pub".into(), Some("file.zip".into()))
        );
    }

    #[test]
    fn what_was_copied_before_the_monitor_was_on_is_not_taken_up() {
        let (mut feed, watch) = monitor();
        assert!(!feed.wanted(), "off until the application says otherwise");
        watch.set_wanted(true);
        assert!(feed.wanted() && feed.listened_to());

        // Already there when the monitor came on.
        assert!(!feed.seen(Some("ftp://example.org/old.zip")));
        assert_eq!(watch.take(), None);
        // Seen again and again: still the same copy.
        assert!(!feed.seen(Some("ftp://example.org/old.zip")));
        // Something else, not an address: noted, not passed on.
        assert!(!feed.seen(Some("a shopping list")));
        assert_eq!(watch.take(), None);
        // A new copy of an address.
        assert!(feed.seen(Some(" ftp://example.org/new.zip ")));
        assert_eq!(watch.take().as_deref(), Some("ftp://example.org/new.zip"));
        assert_eq!(watch.take(), None, "told once");
        // The same address copied again after something else counts again.
        assert!(!feed.seen(None));
        assert!(feed.seen(Some("ftp://example.org/new.zip")));
        // Several before the application looks: the latest.
        assert!(!feed.seen(Some("x")));
        assert!(feed.seen(Some("ftp://example.org/latest.zip")));
        assert_eq!(
            watch.take().as_deref(),
            Some("ftp://example.org/latest.zip")
        );

        // Off and on again: what is there at that moment is not new.
        watch.set_wanted(false);
        assert!(!feed.wanted());
        feed.rest();
        watch.set_wanted(true);
        assert!(!feed.seen(Some("ftp://example.org/while-off.zip")));
        assert_eq!(watch.take(), None);

        // The application gone: nobody to tell.
        drop(watch);
        assert!(!feed.listened_to());
        assert!(!feed.seen(Some("ftp://example.org/nobody.zip")));
    }
}
