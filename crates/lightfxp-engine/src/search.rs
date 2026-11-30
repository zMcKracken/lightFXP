// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Tools > Server File Search": what is looked for, and whether
//! an entry of a listing is it. The walk over the site's folders is the
//! service's; nothing here talks to a server.

use lightfxp_config::rules::mask_matches;
use lightfxp_proto::{Entry, EntryKind, ListingTime};

/// FlashFXP "Type": what kind of entry is wanted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Wanted {
    /// Files and folders.
    #[default]
    All,
    /// Files only.
    Files,
    /// Folders only.
    Folders,
}

/// What a search looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Criteria {
    /// FlashFXP "Name": masks separated by `;`. A mask without wildcards
    /// matches names that contain it. Empty for every name.
    pub name: String,
    /// FlashFXP "Look in": the folder to start from. Empty for the folder
    /// the pane shows.
    pub look_in: Vec<u8>,
    /// FlashFXP "Type".
    pub wanted: Wanted,
    /// FlashFXP "Size at least", in bytes.
    pub at_least: Option<u64>,
    /// FlashFXP "Size at most", in bytes.
    pub at_most: Option<u64>,
    /// FlashFXP "Search Depth": how many levels of folders are looked in,
    /// the starting one included. Zero for all there are.
    pub depth: u32,
    /// FlashFXP "Do not follow folder links", inverted.
    pub follow_links: bool,
    /// Changed at this moment or later, in seconds since 1970 UTC.
    pub not_before: Option<i64>,
    /// Changed before this moment, in seconds since 1970 UTC.
    pub before: Option<i64>,
}

/// Something a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The folder it is in.
    pub folder: Vec<u8>,
    /// What the listing of that folder says about it.
    pub entry: Entry,
}

/// How deep a search goes at most, whatever it was asked: links that lead
/// back up would otherwise never end.
pub const DEEPEST: u32 = 64;

impl Criteria {
    /// Whether an entry is what is being looked for. `today` (year, month,
    /// day) and the site's distance from UTC in minutes turn the date of a
    /// listing into a moment.
    #[must_use]
    pub fn matches(&self, entry: &Entry, today: (u16, u8, u8), zone_minutes: i32) -> bool {
        if entry.is_dot_entry() {
            return false;
        }
        let is_folder = entry.kind == EntryKind::Directory;
        let kind_fits = match self.wanted {
            Wanted::All => true,
            Wanted::Files => !is_folder,
            Wanted::Folders => is_folder,
        };
        kind_fits
            && self.name_fits(&String::from_utf8_lossy(&entry.name))
            && self.size_fits(entry, is_folder)
            && self.date_fits(entry, today, zone_minutes)
    }

    fn name_fits(&self, name: &str) -> bool {
        let mut masks = self
            .name
            .split(';')
            .map(str::trim)
            .filter(|mask| !mask.is_empty())
            .peekable();
        if masks.peek().is_none() {
            return true;
        }
        masks.any(|mask| {
            let plain = !mask.starts_with("rx:") && !mask.contains(['*', '?']);
            if plain {
                mask_matches(&format!("*{mask}*"), name)
            } else {
                mask_matches(mask, name)
            }
        })
    }

    /// A size asked for is the size of a file: a folder never has it, and
    /// neither has a file whose size the listing does not say.
    fn size_fits(&self, entry: &Entry, is_folder: bool) -> bool {
        if self.at_least.is_none() && self.at_most.is_none() {
            return true;
        }
        match entry.size {
            Some(size) if !is_folder => {
                self.at_least.is_none_or(|least| size >= least)
                    && self.at_most.is_none_or(|most| size <= most)
            }
            _ => false,
        }
    }

    fn date_fits(&self, entry: &Entry, today: (u16, u8, u8), zone_minutes: i32) -> bool {
        if self.not_before.is_none() && self.before.is_none() {
            return true;
        }
        let changed = entry
            .modified
            .as_ref()
            .and_then(|time| time.to_unix_seconds(today, zone_minutes));
        match changed {
            Some((seconds, _)) => {
                self.not_before.is_none_or(|start| seconds >= start)
                    && self.before.is_none_or(|end| seconds < end)
            }
            None => false,
        }
    }

    /// Whether to look inside an entry found in a folder at `level`, the
    /// starting folder being level 1.
    #[must_use]
    pub fn descends(&self, entry: &Entry, level: u32) -> bool {
        if entry.is_dot_entry() || level >= DEEPEST || (self.depth != 0 && level >= self.depth) {
            return false;
        }
        match entry.kind {
            EntryKind::Directory => true,
            // A link may lead to a folder: looking is the way to know.
            EntryKind::Symlink => self.follow_links,
            EntryKind::File | EntryKind::Other => false,
        }
    }
}

/// The first moment of a day, in seconds since 1970 UTC. `None` for a
/// date that does not exist.
#[must_use]
pub fn start_of_day(year: u16, month: u8, day: u8) -> Option<i64> {
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > days {
        return None;
    }
    ListingTime::new(Some(year), month, day, None, true)?
        .to_unix_seconds((year, month, day), 0)
        .map(|(seconds, _)| seconds)
}

/// A date written as `YYYY-MM-DD`, as the first moment of that day.
#[must_use]
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.trim().splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    start_of_day(year, month, day)
}

#[cfg(test)]
mod tests {
    use lightfxp_proto::TimeOfDay;

    use super::*;

    const TODAY: (u16, u8, u8) = (2026, 11, 30);

    fn file(name: &str, size: u64) -> Entry {
        let mut entry = Entry::new(name.as_bytes().to_vec(), EntryKind::File);
        entry.size = Some(size);
        entry
    }

    fn folder(name: &str) -> Entry {
        Entry::new(name.as_bytes().to_vec(), EntryKind::Directory)
    }

    fn dated(mut entry: Entry, year: u16, month: u8, day: u8) -> Entry {
        let noon = TimeOfDay {
            hour: 12,
            minute: 0,
            second: Some(0),
        };
        entry.modified = ListingTime::new(Some(year), month, day, Some(noon), true);
        entry
    }

    fn found(criteria: &Criteria, entry: &Entry) -> bool {
        criteria.matches(entry, TODAY, 0)
    }

    #[test]
    fn a_name_is_matched_by_any_mask_and_a_plain_word_anywhere_in_it() {
        let named = |name: &str| Criteria {
            name: name.to_owned(),
            ..Criteria::default()
        };
        let nfo = file("Demo.Project-LFXP.nfo", 10);
        assert!(found(&named(""), &nfo), "no name: every name");
        assert!(found(&named("  ;  "), &nfo));
        assert!(found(&named("*.nfo"), &nfo));
        assert!(found(&named("*.NFO"), &nfo), "case does not matter");
        assert!(found(&named("*.sfv; *.nfo"), &nfo));
        assert!(!found(&named("*.sfv;*.rar"), &nfo));
        // A word without wildcards is looked for anywhere in the name.
        assert!(found(&named("project"), &nfo));
        assert!(!found(&named("sample"), &nfo));
        // With a wildcard the mask is the whole name.
        assert!(!found(&named("project*"), &nfo));
        assert!(found(&named("rx:^demo\\..*\\.nfo$"), &nfo));
        // The entries every listing may carry for the folder itself are never found.
        assert!(!found(&named(""), &folder(".")));
        assert!(!found(&named(""), &folder("..")));
    }

    #[test]
    fn the_kind_and_the_size_asked_for() {
        let all = Criteria::default();
        let files = Criteria {
            wanted: Wanted::Files,
            ..Criteria::default()
        };
        let folders = Criteria {
            wanted: Wanted::Folders,
            ..Criteria::default()
        };
        let link = Entry::new(b"latest".to_vec(), EntryKind::Symlink);
        assert!(found(&all, &file("a", 1)) && found(&all, &folder("b")));
        assert!(found(&files, &file("a", 1)) && !found(&files, &folder("b")));
        assert!(!found(&folders, &file("a", 1)) && found(&folders, &folder("b")));
        assert!(found(&files, &link) && !found(&folders, &link));

        let sized = Criteria {
            at_least: Some(1000),
            at_most: Some(2000),
            ..Criteria::default()
        };
        assert!(!found(&sized, &file("small", 999)));
        assert!(found(&sized, &file("low", 1000)));
        assert!(found(&sized, &file("high", 2000)));
        assert!(!found(&sized, &file("large", 2001)));
        // A size is a file's: a folder has none, and neither has a file
        // the listing gives no size for.
        assert!(!found(&sized, &folder("b")));
        assert!(!found(
            &sized,
            &Entry::new(b"unknown".to_vec(), EntryKind::File)
        ));
        let at_least = Criteria {
            at_least: Some(1),
            ..Criteria::default()
        };
        assert!(found(&at_least, &file("any", u64::MAX)));
        assert!(!found(&at_least, &file("empty", 0)));
    }

    #[test]
    fn the_dates_asked_for() {
        let between = Criteria {
            not_before: parse_day("2026-11-01"),
            before: parse_day("2026-11-16"),
            ..Criteria::default()
        };
        assert!(!found(&between, &dated(file("october", 1), 2026, 10, 31)));
        assert!(found(&between, &dated(file("first", 1), 2026, 11, 1)));
        assert!(found(&between, &dated(file("last", 1), 2026, 11, 15)));
        assert!(!found(&between, &dated(file("after", 1), 2026, 11, 16)));
        // No date in the listing: not known to be in the range.
        assert!(!found(&between, &file("undated", 1)));
        // Without a range the date does not matter.
        assert!(found(&Criteria::default(), &file("undated", 1)));
        let since = Criteria {
            not_before: parse_day("2026-11-01"),
            ..Criteria::default()
        };
        assert!(found(&since, &dated(folder("new"), 2026, 11, 29)));
        assert!(!found(&since, &dated(folder("old"), 2020, 1, 1)));
    }

    #[test]
    fn a_day_is_read_as_its_first_moment_or_not_at_all() {
        assert_eq!(parse_day("1970-01-01"), Some(0));
        assert_eq!(parse_day(" 1970-01-02 "), Some(86_400));
        assert_eq!(parse_day("2000-02-29"), Some(951_782_400));
        for wrong in [
            "",
            "2026",
            "2026-13-01",
            "2026-02-30",
            "yesterday",
            "2026-11",
            "1-2-3-4",
        ] {
            assert_eq!(parse_day(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn how_deep_the_search_goes() {
        let everywhere = Criteria::default();
        let shallow = Criteria {
            depth: 2,
            ..Criteria::default()
        };
        let here_only = Criteria {
            depth: 1,
            ..Criteria::default()
        };
        let sub = folder("sub");
        assert!(everywhere.descends(&sub, 1) && everywhere.descends(&sub, 40));
        assert!(!everywhere.descends(&sub, DEEPEST), "never without an end");
        assert!(shallow.descends(&sub, 1) && !shallow.descends(&sub, 2));
        assert!(!here_only.descends(&sub, 1));
        assert!(!everywhere.descends(&file("a", 1), 1));
        assert!(!everywhere.descends(&folder("."), 1) && !everywhere.descends(&folder(".."), 1));
        // A link is looked into only when asked to.
        let link = Entry::new(b"latest".to_vec(), EntryKind::Symlink);
        assert!(!everywhere.descends(&link, 1));
        let following = Criteria {
            follow_links: true,
            ..Criteria::default()
        };
        assert!(following.descends(&link, 1));
    }
}
