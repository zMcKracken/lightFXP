// SPDX-License-Identifier: GPL-3.0-or-later

//! What to do with one file, decided from what is known about it.
//!
//! Everything here is a pure function of the preferences and the facts: no
//! network, no clock, no disk. The runner gathers the facts, asks here, and
//! does what it is told.

use std::cmp::Ordering;

use lightfxp_config::choices::{CaseConversion, ResumeSupport, TransferMode};
use lightfxp_config::rules::{
    ErrorAction, Existing, RuleAction, SelectiveSet, SkipCandidate, SkipEntry, SkipWhen,
    TransferKind, TransferRules,
};
use lightfxp_config::settings::{Filters, Transfer};
use lightfxp_proto::{ListingTime, Precision};

use crate::queue::Direction;

/// What is known about a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Facts {
    /// Its size in bytes.
    pub size: Option<u64>,
    /// When it was modified, in seconds since 1970 UTC, and how exactly.
    pub modified: Option<(i64, Precision)>,
}

/// Compares two times only as finely as the vaguer of the two is known: a
/// listing that says "5 March" is equal to any moment of that day.
#[must_use]
pub fn compare_times(a: (i64, Precision), b: (i64, Precision)) -> Ordering {
    let unit = a.1.max(b.1).seconds();
    a.0.div_euclid(unit).cmp(&b.0.div_euclid(unit))
}

/// How an existing destination file compares with the source, as the
/// transfer rules want to hear it.
#[must_use]
pub fn existing(source: &Facts, target: &Facts, direction: Direction) -> Existing {
    Existing {
        size: target
            .size
            .zip(source.size)
            .map(|(target, source)| target.cmp(&source)),
        date: target
            .modified
            .zip(source.modified)
            .map(|(target, source)| compare_times(target, source)),
        kind: match direction {
            Direction::Download | Direction::LocalCopy => TransferKind::Download,
            Direction::Upload => TransferKind::Upload,
            Direction::SiteToSite => TransferKind::SiteToSite,
        },
    }
}

/// Why a file is not transferred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Skipped {
    /// A transfer rule says to skip it.
    Rule,
    /// Resuming, and the destination already has all of it.
    AlreadyComplete,
    /// Resuming, and the destination is larger than the source.
    TargetLarger,
    /// The skip list names it.
    SkipList,
    /// "Skip 0 byte files".
    EmptyFile,
    /// "Skip empty folders".
    EmptyFolder,
    /// The Selective Transfer rule set leaves it out.
    Selective,
    /// A hidden local file, with hidden files not shown.
    Hidden,
    /// The person asked said to skip it.
    Declined,
}

impl Skipped {
    /// A short explanation for the log.
    #[must_use]
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Rule => "a transfer rule says to skip it",
            Self::AlreadyComplete => "the destination already has all of it",
            Self::TargetLarger => "the destination is larger than the source",
            Self::SkipList => "it is on the skip list",
            Self::EmptyFile => "it is empty",
            Self::EmptyFolder => "the folder is empty",
            Self::Selective => "the selective transfer rules leave it out",
            Self::Hidden => "it is hidden",
            Self::Declined => "skipped when asked",
        }
    }
}

/// What to do with a file whose destination may already exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Transfer it, starting at this offset.
    Transfer {
        /// Bytes already at the destination that are kept.
        offset: u64,
        /// Rename the existing destination file out of the way first.
        set_aside: bool,
    },
    /// Leave it.
    Skip(Skipped),
    /// Ask the person.
    Ask,
}

/// What resuming needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resuming {
    /// Whether the two ends can resume at all.
    pub possible: bool,
    /// Whether the file is transferred in binary mode.
    pub binary: bool,
    /// "Only resume files transferred in binary mode".
    pub binary_only: bool,
    /// "KB's to Rollback on resumed downloads", in bytes; zero for other
    /// kinds of transfer.
    pub rollback: u64,
}

/// Whether a site lets transfers be resumed. `Auto` trusts what the server
/// said it can do.
#[must_use]
pub const fn can_resume(support: ResumeSupport, server_says: bool) -> bool {
    match support {
        ResumeSupport::Auto => server_says,
        ResumeSupport::Yes => true,
        ResumeSupport::No => false,
    }
}

/// Turns a rule's action into what actually happens to the file.
///
/// `target` is the existing destination file, if there is one. Resuming
/// keeps what is there less the rollback; when resuming is not possible the
/// file is transferred whole, which is what FlashFXP falls back to.
#[must_use]
pub fn verdict(
    action: RuleAction,
    source: &Facts,
    target: Option<&Facts>,
    resuming: Resuming,
) -> Verdict {
    let whole = Verdict::Transfer {
        offset: 0,
        set_aside: false,
    };
    let Some(target) = target else {
        return whole;
    };
    match action {
        RuleAction::Ask => Verdict::Ask,
        RuleAction::Overwrite => whole,
        RuleAction::Skip => Verdict::Skip(Skipped::Rule),
        RuleAction::Rename => Verdict::Transfer {
            offset: 0,
            set_aside: true,
        },
        RuleAction::Resume => {
            if !resuming.possible || (resuming.binary_only && !resuming.binary) {
                return whole;
            }
            // Without both sizes there is no telling where to resume from.
            let (Some(have), Some(want)) = (target.size, source.size) else {
                return whole;
            };
            match have.cmp(&want) {
                Ordering::Greater => Verdict::Skip(Skipped::TargetLarger),
                Ordering::Equal => Verdict::Skip(Skipped::AlreadyComplete),
                Ordering::Less => Verdict::Transfer {
                    offset: have.saturating_sub(resuming.rollback),
                    set_aside: false,
                },
            }
        }
    }
}

/// The action for an existing destination file on the first attempt and on
/// a new attempt after an error. "On transfer error" replaces the rules
/// then, unless it says to use them.
#[must_use]
pub fn action_for(rules: &TransferRules, existing: Existing, after_error: bool) -> RuleAction {
    if !after_error {
        return rules.decide(existing);
    }
    match rules.on_error {
        ErrorAction::Ask => RuleAction::Ask,
        ErrorAction::Overwrite => RuleAction::Overwrite,
        ErrorAction::Skip => RuleAction::Skip,
        ErrorAction::Resume => RuleAction::Resume,
        ErrorAction::Rename => RuleAction::Rename,
        ErrorAction::UseRules => rules.decide(existing),
    }
}

/// How many times a transfer is tried again after failing.
#[must_use]
pub const fn retries(direction: Direction, transfer: &Transfer) -> u32 {
    match direction {
        Direction::Download | Direction::LocalCopy => transfer.retry_downloads,
        Direction::Upload => transfer.retry_uploads,
        Direction::SiteToSite => transfer.retry_site_to_site,
    }
}

/// FlashFXP "Filename Case Conversion".
#[must_use]
pub fn convert_case(name: &str, conversion: CaseConversion) -> String {
    match conversion {
        CaseConversion::None => name.to_owned(),
        CaseConversion::Lower => name.to_lowercase(),
        CaseConversion::Upper => name.to_uppercase(),
        CaseConversion::FirstUpper => {
            let mut characters = name.chars();
            characters.next().map_or_else(String::new, |first| {
                first
                    .to_uppercase()
                    .chain(characters.flat_map(char::to_lowercase))
                    .collect()
            })
        }
    }
}

/// Whether a file is transferred as text. In Auto mode the ASCII list
/// decides: an entry starting with a dot is an extension, any other entry
/// is a whole file name; both without regard to case.
#[must_use]
pub fn is_ascii(name: &str, mode: TransferMode, ascii: &[String]) -> bool {
    match mode {
        TransferMode::Ascii => true,
        TransferMode::Binary => false,
        TransferMode::Auto => {
            let name = name.to_lowercase();
            ascii.iter().any(|entry| {
                let entry = entry.trim().to_lowercase();
                if entry.is_empty() {
                    false
                } else if entry.starts_with('.') {
                    name.ends_with(&entry) && name.len() > entry.len()
                } else {
                    name == entry
                }
            })
        }
    }
}

/// The name an existing file is given by the "Rename" action:
/// `{name}_<yyyymmddhhmmss>{.ext}`, the moment being now.
#[must_use]
pub fn set_aside_name(name: &str, now_unix: u64) -> String {
    let stamp = ListingTime::from_unix_seconds(now_unix).map_or_else(
        || now_unix.to_string(),
        |time| {
            let clock = time.time;
            format!(
                "{:04}{:02}{:02}{:02}{:02}{:02}",
                time.year.unwrap_or(1970),
                time.month,
                time.day,
                clock.map_or(0, |clock| clock.hour),
                clock.map_or(0, |clock| clock.minute),
                clock.and_then(|clock| clock.second).unwrap_or(0),
            )
        },
    );
    match name.rsplit_once('.') {
        // A dot at the very start makes a hidden file, not an extension.
        Some((stem, extension)) if !stem.is_empty() => format!("{stem}_{stamp}.{extension}"),
        _ => format!("{name}_{stamp}"),
    }
}

/// What the skip checks need to know about an item.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    /// Name and path, and whether it is a folder.
    pub item: SkipCandidate<'a>,
    /// The size, for files.
    pub size: Option<u64>,
    /// Whether a person queued it, as opposed to it being found in a folder.
    pub manual: bool,
    /// Whether it is a hidden file on this computer.
    pub hidden_local: bool,
}

/// The preferences the skip checks read.
#[derive(Debug, Clone, Copy)]
pub struct SkipPolicy<'a> {
    /// Options > Filters.
    pub filters: &'a Filters,
    /// The site's "Use skiplist".
    pub site_uses_skiplist: bool,
    /// The site's own skip list entries, used together with the global ones.
    pub site_skiplist: &'a [SkipEntry],
    /// The Selective Transfer rule set in force, if any.
    pub selective: Option<&'a SelectiveSet>,
    /// "Show Hidden Files, folders, or drives": when off, hidden local
    /// items are not transferred either.
    pub show_hidden_local: bool,
}

/// Whether an item is left out before anything is asked of a server, and why.
#[must_use]
pub fn skip_before_transfer(candidate: Candidate<'_>, policy: SkipPolicy<'_>) -> Option<Skipped> {
    if candidate.hidden_local && !policy.show_hidden_local {
        return Some(Skipped::Hidden);
    }
    let filters = policy.filters;
    let applies = match filters.skip_when {
        SkipWhen::Both => true,
        SkipWhen::Automatic => !candidate.manual,
        SkipWhen::Manual => candidate.manual,
    };
    if filters.skiplist_enabled && policy.site_uses_skiplist && applies {
        let listed = filters
            .skiplist
            .iter()
            .chain(policy.site_skiplist)
            .any(|entry| entry.matches(candidate.item));
        if listed {
            return Some(Skipped::SkipList);
        }
    }
    if !candidate.item.is_folder && filters.skip_empty_files && candidate.size == Some(0) {
        return Some(Skipped::EmptyFile);
    }
    if let Some(set) = policy.selective {
        let list = if candidate.item.is_folder {
            &set.folders
        } else {
            &set.files
        };
        if !list.allows(candidate.item.name) {
            return Some(Skipped::Selective);
        }
    }
    None
}

/// The masks of a queued deletion's "File Mask": several separated by `;`.
/// Empty, `*` or `*.*` mean everything.
#[must_use]
pub fn deletion_matches(mask: &str, name: &str) -> bool {
    let masks: Vec<&str> = mask
        .split(';')
        .map(str::trim)
        .filter(|mask| !mask.is_empty())
        .collect();
    masks.is_empty()
        || masks
            .iter()
            .any(|mask| *mask == "*.*" || lightfxp_config::rules::mask_matches(mask, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lightfxp_config::rules::{
        DateTest, MaskList, Rule, SelectiveAction, SizeTest, SkipCompare,
    };

    const DAY: i64 = 86_400;

    fn facts(size: u64) -> Facts {
        Facts {
            size: Some(size),
            modified: None,
        }
    }

    const RESUMABLE: Resuming = Resuming {
        possible: true,
        binary: true,
        binary_only: true,
        rollback: 0,
    };

    const WHOLE: Verdict = Verdict::Transfer {
        offset: 0,
        set_aside: false,
    };

    #[test]
    fn times_are_compared_as_finely_as_the_vaguer_one_allows() {
        let exact = |seconds| (seconds, Precision::Seconds);
        assert_eq!(compare_times(exact(100), exact(100)), Ordering::Equal);
        assert_eq!(compare_times(exact(100), exact(101)), Ordering::Less);
        assert_eq!(compare_times(exact(101), exact(100)), Ordering::Greater);

        // `ls -l` gives minutes: 18:31:00 and 18:31:59 are the same time.
        let minute = (1_795_977_060, Precision::Minutes);
        assert_eq!(
            compare_times(minute, exact(1_795_977_060 + 59)),
            Ordering::Equal
        );
        assert_eq!(
            compare_times(minute, exact(1_795_977_060 + 60)),
            Ordering::Less
        );
        assert_eq!(
            compare_times(exact(1_795_977_060 - 1), minute),
            Ordering::Less
        );

        // An old file listed by day equals any moment of that day.
        let day = (20_000 * DAY, Precision::Days);
        assert_eq!(
            compare_times(day, exact(20_000 * DAY + DAY - 1)),
            Ordering::Equal
        );
        assert_eq!(compare_times(day, exact(20_001 * DAY)), Ordering::Less);
        assert_eq!(compare_times(exact(20_000 * DAY - 1), day), Ordering::Less);
        assert_eq!(
            compare_times(day, minute),
            compare_times(day, exact(minute.0))
        );
        // Before 1970 the day boundaries still fall at midnight.
        assert_eq!(
            compare_times((-1, Precision::Days), (-DAY, Precision::Seconds)),
            Ordering::Equal
        );
    }

    #[test]
    fn what_the_rules_are_told_about_an_existing_file() {
        let source = Facts {
            size: Some(100),
            modified: Some((1000, Precision::Seconds)),
        };
        let smaller_older = Facts {
            size: Some(40),
            modified: Some((900, Precision::Seconds)),
        };
        let told = existing(&source, &smaller_older, Direction::Upload);
        assert_eq!(told.size, Some(Ordering::Less));
        assert_eq!(told.date, Some(Ordering::Less));
        assert_eq!(told.kind, TransferKind::Upload);

        // What is not known is not guessed.
        let unknown = existing(&source, &Facts::default(), Direction::SiteToSite);
        assert_eq!((unknown.size, unknown.date), (None, None));
        assert_eq!(unknown.kind, TransferKind::SiteToSite);
        assert_eq!(
            existing(&source, &source, Direction::Download).kind,
            TransferKind::Download
        );
        assert_eq!(
            existing(&source, &source, Direction::LocalCopy).kind,
            TransferKind::Download
        );
    }

    #[test]
    fn a_file_that_is_not_there_yet_is_simply_transferred() {
        for action in [
            RuleAction::Ask,
            RuleAction::Overwrite,
            RuleAction::Skip,
            RuleAction::Resume,
            RuleAction::Rename,
        ] {
            assert_eq!(
                verdict(action, &facts(100), None, RESUMABLE),
                WHOLE,
                "{action:?}"
            );
        }
    }

    #[test]
    fn every_action_on_an_existing_file() {
        let (source, target) = (facts(100), facts(40));
        assert_eq!(
            verdict(RuleAction::Ask, &source, Some(&target), RESUMABLE),
            Verdict::Ask
        );
        assert_eq!(
            verdict(RuleAction::Overwrite, &source, Some(&target), RESUMABLE),
            WHOLE
        );
        assert_eq!(
            verdict(RuleAction::Skip, &source, Some(&target), RESUMABLE),
            Verdict::Skip(Skipped::Rule)
        );
        assert_eq!(
            verdict(RuleAction::Rename, &source, Some(&target), RESUMABLE),
            Verdict::Transfer {
                offset: 0,
                set_aside: true
            }
        );
        assert_eq!(
            verdict(RuleAction::Resume, &source, Some(&target), RESUMABLE),
            Verdict::Transfer {
                offset: 40,
                set_aside: false
            }
        );
    }

    #[test]
    fn resuming_in_every_combination() {
        let resume = |have: Option<u64>, want: Option<u64>, resuming: Resuming| {
            let source = Facts {
                size: want,
                modified: None,
            };
            let target = Facts {
                size: have,
                modified: None,
            };
            verdict(RuleAction::Resume, &source, Some(&target), resuming)
        };
        let from = |offset| Verdict::Transfer {
            offset,
            set_aside: false,
        };

        // The three orderings of the sizes.
        assert_eq!(resume(Some(40), Some(100), RESUMABLE), from(40));
        assert_eq!(resume(Some(0), Some(100), RESUMABLE), from(0));
        assert_eq!(
            resume(Some(100), Some(100), RESUMABLE),
            Verdict::Skip(Skipped::AlreadyComplete)
        );
        assert_eq!(
            resume(Some(101), Some(100), RESUMABLE),
            Verdict::Skip(Skipped::TargetLarger)
        );
        assert_eq!(
            resume(Some(0), Some(0), RESUMABLE),
            Verdict::Skip(Skipped::AlreadyComplete)
        );

        // A size that is not known: transfer the whole file.
        assert_eq!(resume(None, Some(100), RESUMABLE), WHOLE);
        assert_eq!(resume(Some(40), None, RESUMABLE), WHOLE);

        // The site cannot resume, or the file is text and only binary resumes.
        for possible in [false, true] {
            for binary in [false, true] {
                for binary_only in [false, true] {
                    let resuming = Resuming {
                        possible,
                        binary,
                        binary_only,
                        rollback: 0,
                    };
                    let expected = if possible && (binary || !binary_only) {
                        from(40)
                    } else {
                        WHOLE
                    };
                    assert_eq!(
                        resume(Some(40), Some(100), resuming),
                        expected,
                        "possible={possible} binary={binary} binary_only={binary_only}"
                    );
                }
            }
        }

        // Rollback re-sends the tail of what is there, and never goes below zero.
        let rollback = |bytes| Resuming {
            rollback: bytes,
            ..RESUMABLE
        };
        assert_eq!(resume(Some(40), Some(100), rollback(16)), from(24));
        assert_eq!(resume(Some(40), Some(100), rollback(40)), from(0));
        assert_eq!(resume(Some(40), Some(100), rollback(1000)), from(0));
        // A complete file stays complete whatever the rollback.
        assert_eq!(
            resume(Some(100), Some(100), rollback(16)),
            Verdict::Skip(Skipped::AlreadyComplete)
        );
    }

    #[test]
    fn resume_support_of_a_site() {
        for server_says in [false, true] {
            assert_eq!(can_resume(ResumeSupport::Auto, server_says), server_says);
            assert!(can_resume(ResumeSupport::Yes, server_says));
            assert!(!can_resume(ResumeSupport::No, server_says));
        }
        assert_eq!(ResumeSupport::ALL.len(), 3);
    }

    #[test]
    fn after_an_error_the_error_action_replaces_the_rules() {
        let rules = |on_error| TransferRules {
            rules: vec![Rule {
                size: SizeTest::Smaller,
                date: DateTest::Any,
                transfer: None,
                action: RuleAction::Skip,
            }],
            no_match: RuleAction::Overwrite,
            on_error,
            ..TransferRules::default()
        };
        let smaller = Existing {
            size: Some(Ordering::Less),
            date: None,
            kind: TransferKind::Download,
        };
        let equal = Existing {
            size: Some(Ordering::Equal),
            ..smaller
        };
        // First attempt: the rules, whatever the error action.
        for on_error in [ErrorAction::Ask, ErrorAction::Resume, ErrorAction::UseRules] {
            assert_eq!(
                action_for(&rules(on_error), smaller, false),
                RuleAction::Skip
            );
            assert_eq!(
                action_for(&rules(on_error), equal, false),
                RuleAction::Overwrite
            );
        }
        // After an error: each error action.
        for (on_error, expected) in [
            (ErrorAction::Ask, RuleAction::Ask),
            (ErrorAction::Overwrite, RuleAction::Overwrite),
            (ErrorAction::Skip, RuleAction::Skip),
            (ErrorAction::Resume, RuleAction::Resume),
            (ErrorAction::Rename, RuleAction::Rename),
        ] {
            assert_eq!(
                action_for(&rules(on_error), equal, true),
                expected,
                "{on_error:?}"
            );
        }
        assert_eq!(
            action_for(&rules(ErrorAction::UseRules), smaller, true),
            RuleAction::Skip
        );
        assert_eq!(
            action_for(&rules(ErrorAction::UseRules), equal, true),
            RuleAction::Overwrite
        );
    }

    #[test]
    fn each_kind_of_transfer_has_its_own_number_of_retries() {
        let transfer = Transfer {
            retry_uploads: 1,
            retry_downloads: 2,
            retry_site_to_site: 3,
            ..Transfer::default()
        };
        assert_eq!(retries(Direction::Upload, &transfer), 1);
        assert_eq!(retries(Direction::Download, &transfer), 2);
        assert_eq!(retries(Direction::SiteToSite, &transfer), 3);
        assert_eq!(retries(Direction::LocalCopy, &transfer), 2);
    }

    #[test]
    fn case_conversion() {
        let name = "mIxEd Name.TXT";
        assert_eq!(convert_case(name, CaseConversion::None), name);
        assert_eq!(convert_case(name, CaseConversion::Lower), "mixed name.txt");
        assert_eq!(convert_case(name, CaseConversion::Upper), "MIXED NAME.TXT");
        assert_eq!(
            convert_case(name, CaseConversion::FirstUpper),
            "Mixed name.txt"
        );
        assert_eq!(convert_case("", CaseConversion::FirstUpper), "");
        assert_eq!(convert_case("éCOLE", CaseConversion::FirstUpper), "École");
        assert_eq!(convert_case("ПРИВЕТ", CaseConversion::Lower), "привет");
        assert_eq!(CaseConversion::ALL.len(), 4);
    }

    #[test]
    fn transfer_mode() {
        let ascii: Vec<String> = [".txt", ".NFO", "Makefile", " .sfv ", ""]
            .map(str::to_owned)
            .to_vec();
        for name in ["anything.bin", "notes.txt", "Makefile"] {
            assert!(is_ascii(name, TransferMode::Ascii, &ascii));
            assert!(!is_ascii(name, TransferMode::Binary, &ascii));
        }
        let auto = |name: &str| is_ascii(name, TransferMode::Auto, &ascii);
        assert!(auto("notes.txt"));
        assert!(auto("NOTES.TXT"), "without regard to case");
        assert!(auto("release.nfo"));
        assert!(auto("check.sfv"), "spaces around an entry do not count");
        assert!(auto("makefile"), "a whole name");
        assert!(!auto("Makefile.bak"), "a whole name is not a prefix");
        assert!(!auto("archive.txt.gz"), "only the last extension counts");
        assert!(!auto("txt"), "the extension needs its dot");
        assert!(
            !auto(".txt"),
            "a file called just .txt has no name before the extension"
        );
        assert!(!auto("movie.mkv"));
        assert!(!is_ascii("notes.txt", TransferMode::Auto, &[]));
        assert_eq!(TransferMode::ALL.len(), 3);
    }

    #[test]
    fn the_name_an_existing_file_is_set_aside_under() {
        // 2026-11-29 20:11:08 UTC.
        let now = 1_795_983_068;
        assert_eq!(set_aside_name("file.bin", now), "file_20261129201108.bin");
        assert_eq!(
            set_aside_name("archive.tar.gz", now),
            "archive.tar_20261129201108.gz"
        );
        assert_eq!(set_aside_name("README", now), "README_20261129201108");
        assert_eq!(set_aside_name(".hidden", now), ".hidden_20261129201108");
        assert_eq!(set_aside_name("x.y", 0), "x_19700101000000.y");
    }

    fn candidate(
        name: &'static str,
        is_folder: bool,
        size: Option<u64>,
        manual: bool,
    ) -> Candidate<'static> {
        Candidate {
            item: SkipCandidate {
                name,
                path: "/site/incoming/x",
                is_folder,
            },
            size,
            manual,
            hidden_local: false,
        }
    }

    fn entry(pattern: &str, compare: SkipCompare) -> SkipEntry {
        SkipEntry {
            pattern: pattern.to_owned(),
            compare,
        }
    }

    #[test]
    fn the_skip_list_in_every_combination_of_its_switches() {
        let file = |manual| candidate("movie.nfo", false, Some(10), manual);
        for enabled in [false, true] {
            for site_uses in [false, true] {
                for when in [SkipWhen::Both, SkipWhen::Automatic, SkipWhen::Manual] {
                    for manual in [false, true] {
                        let filters = Filters {
                            skiplist: vec![entry("*.nfo", SkipCompare::FileName)],
                            skiplist_enabled: enabled,
                            skip_when: when,
                            ..Filters::default()
                        };
                        let policy = SkipPolicy {
                            filters: &filters,
                            site_uses_skiplist: site_uses,
                            site_skiplist: &[],
                            selective: None,
                            show_hidden_local: true,
                        };
                        let applies = match when {
                            SkipWhen::Both => true,
                            SkipWhen::Automatic => !manual,
                            SkipWhen::Manual => manual,
                        };
                        let expected =
                            (enabled && site_uses && applies).then_some(Skipped::SkipList);
                        assert_eq!(
                            skip_before_transfer(file(manual), policy),
                            expected,
                            "enabled={enabled} site={site_uses} when={when:?} manual={manual}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn site_entries_add_to_the_global_skip_list() {
        let filters = Filters {
            skiplist: vec![entry("*.nfo", SkipCompare::FileName)],
            ..Filters::default()
        };
        let site = [entry("Sample", SkipCompare::FolderName)];
        let policy = SkipPolicy {
            filters: &filters,
            site_uses_skiplist: true,
            site_skiplist: &site,
            selective: None,
            show_hidden_local: true,
        };
        assert_eq!(
            skip_before_transfer(candidate("a.nfo", false, None, true), policy),
            Some(Skipped::SkipList)
        );
        assert_eq!(
            skip_before_transfer(candidate("Sample", true, None, true), policy),
            Some(Skipped::SkipList)
        );
        assert_eq!(
            skip_before_transfer(candidate("Sample", false, None, true), policy),
            None,
            "a file called Sample is not the folder the entry names"
        );
        assert_eq!(
            skip_before_transfer(candidate("a.r00", false, None, true), policy),
            None
        );
    }

    #[test]
    fn empty_files_hidden_files_and_selective_transfer() {
        let policy_with = |filters: &'static Filters, selective, show_hidden| SkipPolicy {
            filters,
            site_uses_skiplist: true,
            site_skiplist: &[],
            selective,
            show_hidden_local: show_hidden,
        };
        let skip_empty: &'static Filters = Box::leak(Box::new(Filters {
            skip_empty_files: true,
            ..Filters::default()
        }));
        let plain: &'static Filters = Box::leak(Box::new(Filters::default()));

        let empty = candidate("empty.bin", false, Some(0), true);
        assert_eq!(
            skip_before_transfer(empty, policy_with(skip_empty, None, true)),
            Some(Skipped::EmptyFile)
        );
        assert_eq!(
            skip_before_transfer(empty, policy_with(plain, None, true)),
            None,
            "off by default"
        );
        let unknown = candidate("unknown.bin", false, None, true);
        assert_eq!(
            skip_before_transfer(unknown, policy_with(skip_empty, None, true)),
            None,
            "a size that is not known is not zero"
        );
        let folder = candidate("dir", true, Some(0), true);
        assert_eq!(
            skip_before_transfer(folder, policy_with(skip_empty, None, true)),
            None
        );

        let hidden = Candidate {
            hidden_local: true,
            ..candidate(".secret", false, Some(5), true)
        };
        assert_eq!(
            skip_before_transfer(hidden, policy_with(plain, None, false)),
            Some(Skipped::Hidden)
        );
        assert_eq!(
            skip_before_transfer(hidden, policy_with(plain, None, true)),
            None
        );

        // Selective transfer: files and folders have their own lists.
        let only_rar: &'static SelectiveSet = Box::leak(Box::new(SelectiveSet {
            name: "rar only".to_owned(),
            files: MaskList {
                masks: vec!["*.r??".to_owned(), "*.rar".to_owned()],
                action: SelectiveAction::Transfer,
            },
            folders: MaskList {
                masks: vec!["Sample".to_owned()],
                action: SelectiveAction::Skip,
            },
        }));
        let selective = policy_with(plain, Some(only_rar), true);
        assert_eq!(
            skip_before_transfer(candidate("a.r00", false, None, false), selective),
            None
        );
        assert_eq!(
            skip_before_transfer(candidate("a.nfo", false, None, false), selective),
            Some(Skipped::Selective)
        );
        assert_eq!(
            skip_before_transfer(candidate("Sample", true, None, false), selective),
            Some(Skipped::Selective)
        );
        assert_eq!(
            skip_before_transfer(candidate("Subs", true, None, false), selective),
            None
        );
    }

    #[test]
    fn deletion_masks() {
        for everything in ["", "*", "*.*", " ; ", "*.*;*.nfo"] {
            assert!(deletion_matches(everything, "any.file"), "{everything:?}");
            assert!(
                deletion_matches(everything, "noextension"),
                "{everything:?}"
            );
        }
        assert!(deletion_matches("*.nfo;*.sfv", "a.NFO"));
        assert!(deletion_matches("*.nfo ; *.sfv", "a.sfv"));
        assert!(!deletion_matches("*.nfo;*.sfv", "a.r00"));
    }

    #[test]
    fn every_reason_has_words() {
        for skipped in [
            Skipped::Rule,
            Skipped::AlreadyComplete,
            Skipped::TargetLarger,
            Skipped::SkipList,
            Skipped::EmptyFile,
            Skipped::EmptyFolder,
            Skipped::Selective,
            Skipped::Hidden,
            Skipped::Declined,
        ] {
            assert!(skipped.reason().len() > 5);
        }
    }
}
