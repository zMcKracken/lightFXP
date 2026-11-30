// SPDX-License-Identifier: GPL-3.0-or-later

//! File transfer rules, the skip list and name masks.
//!
//! These are FlashFXP's "File Transfer Rules" and "Filters" dialogs. The
//! types are settings, and the decisions they encode are pure functions kept
//! next to them, so they can be tested without a server.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Masks
// ---------------------------------------------------------------------------

/// Whether `name` matches a FlashFXP mask.
///
/// Masks are case-insensitive and support `*`, `?`, `[set]`, `[^set]`, ranges
/// such as `[a-z]` and backslash escapes. A mask starting with `rx:` is a
/// regular expression instead. A mask that cannot be understood matches
/// nothing.
#[must_use]
pub fn mask_matches(mask: &str, name: &str) -> bool {
    if let Some(expression) = mask.strip_prefix("rx:") {
        return regex::RegexBuilder::new(expression.trim())
            .case_insensitive(true)
            .build()
            .is_ok_and(|regex| regex.is_match(name));
    }
    let mask: Vec<char> = mask.chars().flat_map(char::to_lowercase).collect();
    let name: Vec<char> = name.chars().flat_map(char::to_lowercase).collect();
    glob(&mask, &name)
}

/// Wildcard matching with one level of backtracking per `*`.
fn glob(mask: &[char], name: &[char]) -> bool {
    let (mut m, mut n) = (0, 0);
    // Where to resume after the most recent `*`: mask position and name position.
    let mut star: Option<(usize, usize)> = None;

    while n < name.len() {
        let step = match mask.get(m) {
            Some('*') => {
                star = Some((m + 1, n));
                m += 1;
                continue;
            }
            Some('?') => Some(m + 1),
            Some('[') => match class(mask.get(m + 1..).unwrap_or(&[]), name.get(n).copied()) {
                Some((true, used)) => Some(m + 1 + used),
                Some((false, _)) => None,
                // An unterminated class: the bracket is an ordinary character.
                None => (name.get(n) == Some(&'[')).then_some(m + 1),
            },
            Some('\\') => {
                (mask.get(m + 1) == name.get(n) && mask.get(m + 1).is_some()).then_some(m + 2)
            }
            Some(literal) => (Some(literal) == name.get(n)).then_some(m + 1),
            None => None,
        };
        match (step, star) {
            (Some(next), _) => {
                m = next;
                n += 1;
            }
            // Let the last `*` swallow one more character and try again.
            (None, Some((after_star, started))) => {
                m = after_star;
                n = started + 1;
                star = Some((after_star, started + 1));
            }
            (None, None) => return false,
        }
    }
    mask.get(m..).unwrap_or(&[]).iter().all(|&rest| rest == '*')
}

/// Matches a character against the class that starts after a `[`. Returns
/// whether it matched and how many mask characters the class takes, or `None`
/// if the class is never closed.
fn class(mask: &[char], candidate: Option<char>) -> Option<(bool, usize)> {
    let negated = matches!(mask.first(), Some('^' | '!'));
    let mut index = usize::from(negated);
    let mut matched = false;
    let mut first = true;
    loop {
        let mut current = *mask.get(index)?;
        if current == ']' && !first {
            return Some((matched != negated, index + 1));
        }
        first = false;
        if current == '\\' {
            index += 1;
            current = *mask.get(index)?;
        }
        // A range such as `a-z`, unless the dash is the last character.
        if mask.get(index + 1) == Some(&'-') && mask.get(index + 2).is_some_and(|&end| end != ']') {
            let end = *mask.get(index + 2)?;
            matched |= candidate.is_some_and(|c| (current..=end).contains(&c));
            index += 3;
        } else {
            matched |= candidate == Some(current);
            index += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Skip list
// ---------------------------------------------------------------------------

/// FlashFXP skip list "Compare": what a pattern is matched against.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipCompare {
    /// Name of File.
    FileName,
    /// Name of Folder.
    FolderName,
    /// Path of File.
    FilePath,
    /// Path of Folder.
    FolderPath,
    /// Any.
    #[default]
    Any,
}

/// One entry of a skip list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SkipEntry {
    /// The mask.
    pub pattern: String,
    /// What it is compared with.
    #[serde(default)]
    pub compare: SkipCompare,
}

/// An item a skip list is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkipCandidate<'a> {
    /// Its name, without the path.
    pub name: &'a str,
    /// Its full path.
    pub path: &'a str,
    /// Whether it is a folder.
    pub is_folder: bool,
}

impl SkipEntry {
    /// Whether this entry says to skip the item.
    #[must_use]
    pub fn matches(&self, item: SkipCandidate<'_>) -> bool {
        let matches = |text| mask_matches(&self.pattern, text);
        match self.compare {
            SkipCompare::FileName => !item.is_folder && matches(item.name),
            SkipCompare::FolderName => item.is_folder && matches(item.name),
            SkipCompare::FilePath => !item.is_folder && matches(item.path),
            SkipCompare::FolderPath => item.is_folder && matches(item.path),
            SkipCompare::Any => matches(item.name) || matches(item.path),
        }
    }
}

/// FlashFXP skip list "When to skip".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkipWhen {
    /// Automatic File Transfers: items found while expanding a queued folder.
    Automatic,
    /// Manual File Transfers: items the user queued directly.
    Manual,
    /// Both.
    #[default]
    Both,
}

// ---------------------------------------------------------------------------
// File transfer rules
// ---------------------------------------------------------------------------

/// FlashFXP rule field "Size": the destination compared with the source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SizeTest {
    /// No Compare.
    #[default]
    Any,
    /// Smaller.
    Smaller,
    /// Equal.
    Equal,
    /// Larger.
    Larger,
    /// Different.
    Different,
}

/// FlashFXP rule field "Date": the destination compared with the source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DateTest {
    /// No Compare.
    #[default]
    Any,
    /// Older.
    Older,
    /// Equal.
    Equal,
    /// Newer.
    Newer,
    /// Different.
    Different,
}

/// The kind of a transfer, as rules see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransferKind {
    /// Download.
    Download,
    /// Upload.
    Upload,
    /// Site to Site.
    SiteToSite,
}

/// FlashFXP rule field "Action".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuleAction {
    /// Ask.
    #[default]
    Ask,
    /// Overwrite.
    Overwrite,
    /// Skip.
    Skip,
    /// Resume: transfer the remainder if the destination is smaller, skip if
    /// it is larger.
    Resume,
    /// Rename the existing destination file, then transfer.
    Rename,
}

/// FlashFXP "On transfer error".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorAction {
    /// Ask.
    Ask,
    /// Overwrite.
    Overwrite,
    /// Skip.
    Skip,
    /// Resume.
    #[default]
    Resume,
    /// Rename.
    Rename,
    /// Use Rules: evaluate the rule list again.
    UseRules,
}

/// One rule of the list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    /// The size condition.
    pub size: SizeTest,
    /// The date condition.
    pub date: DateTest,
    /// The transfer kind it applies to; `None` is "No Compare".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer: Option<TransferKind>,
    /// What to do when it matches.
    pub action: RuleAction,
}

/// What is known about a destination file that already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Existing {
    /// The destination's size compared with the source's, when both are known.
    pub size: Option<Ordering>,
    /// The destination's date compared with the source's, when both are known.
    pub date: Option<Ordering>,
    /// The kind of transfer.
    pub kind: TransferKind,
}

impl Rule {
    /// Whether the rule applies to an existing destination file.
    ///
    /// A condition on something unknown never matches: a rule about sizes
    /// says nothing when a size could not be obtained.
    #[must_use]
    pub fn matches(&self, existing: Existing) -> bool {
        let size = match (self.size, existing.size) {
            (SizeTest::Any, _) => true,
            (_, None) => false,
            (SizeTest::Smaller, Some(order)) => order == Ordering::Less,
            (SizeTest::Equal, Some(order)) => order == Ordering::Equal,
            (SizeTest::Larger, Some(order)) => order == Ordering::Greater,
            (SizeTest::Different, Some(order)) => order != Ordering::Equal,
        };
        let date = match (self.date, existing.date) {
            (DateTest::Any, _) => true,
            (_, None) => false,
            (DateTest::Older, Some(order)) => order == Ordering::Less,
            (DateTest::Equal, Some(order)) => order == Ordering::Equal,
            (DateTest::Newer, Some(order)) => order == Ordering::Greater,
            (DateTest::Different, Some(order)) => order != Ordering::Equal,
        };
        size && date && self.transfer.is_none_or(|kind| kind == existing.kind)
    }

    /// Whether every case `other` matches is already matched by this rule, so
    /// that `other`, placed after it, can never apply.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        let size = match (self.size, other.size) {
            (SizeTest::Any, _)
            | (SizeTest::Different, SizeTest::Smaller | SizeTest::Larger | SizeTest::Different) => {
                true
            }
            (mine, theirs) => mine == theirs,
        };
        let date = match (self.date, other.date) {
            (DateTest::Any, _)
            | (DateTest::Different, DateTest::Older | DateTest::Newer | DateTest::Different) => {
                true
            }
            (mine, theirs) => mine == theirs,
        };
        size && date && (self.transfer.is_none() || self.transfer == other.transfer)
    }
}

/// FlashFXP "File Transfer Rules": an ordered list where the first matching
/// rule wins, with its fallbacks and advanced settings.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent option"
)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct TransferRules {
    /// The rules, in order.
    pub rules: Vec<Rule>,
    /// "If no rules match then".
    pub no_match: RuleAction,
    /// "On transfer error".
    pub on_error: ErrorAction,
    /// "When asked, wait specified number of seconds, then overwrite". Zero waits for ever.
    pub ask_timeout_seconds: u32,
    /// "KB's to Rollback on resumed downloads".
    pub rollback_kb: u32,
    /// "Only resume files transferred in binary mode".
    pub resume_binary_only: bool,
    /// "Request size/date prior to transfer".
    pub request_size_and_date: bool,
    /// "Preserve file Date: Upload".
    pub preserve_date_upload: bool,
    /// "Preserve file Date: Download".
    pub preserve_date_download: bool,
    /// "Preserve file Date: Site to Site".
    pub preserve_date_site_to_site: bool,
}

impl Default for TransferRules {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            no_match: RuleAction::Ask,
            on_error: ErrorAction::Resume,
            ask_timeout_seconds: 0,
            rollback_kb: 0,
            resume_binary_only: true,
            request_size_and_date: false,
            preserve_date_upload: false,
            preserve_date_download: true,
            preserve_date_site_to_site: false,
        }
    }
}

impl TransferRules {
    /// What to do about a destination file that already exists: the action of
    /// the first rule that matches, or the "no rules match" action.
    #[must_use]
    pub fn decide(&self, existing: Existing) -> RuleAction {
        self.rules
            .iter()
            .find(|rule| rule.matches(existing))
            .map_or(self.no_match, |rule| rule.action)
    }

    /// The positions of rules that can never apply because an earlier rule
    /// covers them. FlashFXP shows these struck out in red.
    #[must_use]
    pub fn unreachable(&self) -> Vec<usize> {
        self.rules
            .iter()
            .enumerate()
            .filter(|(index, rule)| {
                self.rules
                    .iter()
                    .take(*index)
                    .any(|earlier| earlier.covers(rule))
            })
            .map(|(index, _)| index)
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Selective transfer
// ---------------------------------------------------------------------------

/// What a selective-transfer mask list does with the names it matches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SelectiveAction {
    /// Transfer only what matches.
    #[default]
    Transfer,
    /// Skip what matches.
    Skip,
}

/// A list of masks with one action for the whole list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct MaskList {
    /// The masks.
    pub masks: Vec<String>,
    /// The action.
    pub action: SelectiveAction,
}

impl MaskList {
    /// Whether an item with this name is let through.
    ///
    /// An empty list with action Skip lets nothing through: FlashFXP's help
    /// warns about exactly that, and the behaviour is kept.
    #[must_use]
    pub fn allows(&self, name: &str) -> bool {
        let matched = self.masks.iter().any(|mask| mask_matches(mask, name));
        match self.action {
            SelectiveAction::Transfer => self.masks.is_empty() || matched,
            SelectiveAction::Skip => !self.masks.is_empty() && !matched,
        }
    }
}

/// FlashFXP "Selective Transfer" rule set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct SelectiveSet {
    /// Its name; `<default>` is the one that cannot be deleted.
    pub name: String,
    /// The file list.
    pub files: MaskList,
    /// The folder list.
    pub folders: MaskList,
}

/// FlashFXP "Highlights" entry: a mask and the colour of the names it matches.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Highlight {
    /// The mask.
    pub mask: String,
    /// The colour, as `#rrggbb`.
    pub colour: String,
}

alternatives! {
    SkipCompare => [
        SkipCompare::FileName,
        SkipCompare::FolderName,
        SkipCompare::FilePath,
        SkipCompare::FolderPath,
        SkipCompare::Any,
    ],
    SizeTest => [
        SizeTest::Any,
        SizeTest::Smaller,
        SizeTest::Equal,
        SizeTest::Larger,
        SizeTest::Different,
    ],
    DateTest => [
        DateTest::Any,
        DateTest::Older,
        DateTest::Equal,
        DateTest::Newer,
        DateTest::Different,
    ],
    TransferKind => [
        TransferKind::Download,
        TransferKind::Upload,
        TransferKind::SiteToSite,
    ],
    SkipWhen => [SkipWhen::Automatic, SkipWhen::Manual, SkipWhen::Both],
    RuleAction => [
        RuleAction::Ask,
        RuleAction::Overwrite,
        RuleAction::Skip,
        RuleAction::Resume,
        RuleAction::Rename,
    ],
    ErrorAction => [
        ErrorAction::Ask,
        ErrorAction::Overwrite,
        ErrorAction::Skip,
        ErrorAction::Resume,
        ErrorAction::Rename,
        ErrorAction::UseRules,
    ],
}
structured!(
    Vec<SkipEntry>,
    Vec<Highlight>,
    Vec<SelectiveSet>,
    Vec<Rule>,
    TransferRules
);

impl TransferRules {
    /// The names of the settings, as they appear in files.
    pub const KEYS: &'static [&'static str] = &[
        "rules",
        "no_match",
        "on_error",
        "ask_timeout_seconds",
        "rollback_kb",
        "resume_binary_only",
        "request_size_and_date",
        "preserve_date_upload",
        "preserve_date_download",
        "preserve_date_site_to_site",
    ];

    /// Every setting of the rules with its description and how it is
    /// edited, as the macro sections give theirs.
    #[must_use]
    pub fn described() -> Vec<crate::describe::Described> {
        use crate::describe::{Describe, Described};
        let one = |key, doc, kind| Described { key, doc, kind };
        vec![
            one(
                "rules",
                " \"File Transfer Rules\": the rules, in order.",
                <Vec<Rule>>::kind(),
            ),
            one(
                "no_match",
                " \"If no rules match then\".",
                RuleAction::kind(),
            ),
            one("on_error", " \"On transfer error\".", ErrorAction::kind()),
            one(
                "ask_timeout_seconds",
                " \"When asked, wait specified number of seconds, then overwrite\". Zero waits for ever.",
                u32::kind(),
            ),
            one(
                "rollback_kb",
                " \"KB's to Rollback on resumed downloads\".",
                u32::kind(),
            ),
            one(
                "resume_binary_only",
                " \"Only resume files transferred in binary mode\".",
                bool::kind(),
            ),
            one(
                "request_size_and_date",
                " \"Request size/date prior to transfer\".",
                bool::kind(),
            ),
            one(
                "preserve_date_upload",
                " \"Preserve file Date: Upload\".",
                bool::kind(),
            ),
            one(
                "preserve_date_download",
                " \"Preserve file Date: Download\".",
                bool::kind(),
            ),
            one(
                "preserve_date_site_to_site",
                " \"Preserve file Date: Site to Site\".",
                bool::kind(),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards() {
        for (mask, name, expected) in [
            ("*", "anything.txt", true),
            ("*", "", true),
            ("*.sfv", "release.sfv", true),
            ("*.sfv", "release.SFV", true),
            ("*.SFV", "release.sfv", true),
            ("*.sfv", "release.sfv.bak", false),
            ("*.r??", "release.r00", true),
            ("*.r??", "release.r0", false),
            ("?", "a", true),
            ("?", "", false),
            ("?", "ab", false),
            ("a*b*c", "aXXbYYc", true),
            ("a*b*c", "abc", true),
            ("a*b*c", "aXXbYY", false),
            ("*sample*", "Release-Sample-720p.mkv", true),
            ("exact.nfo", "exact.nfo", true),
            ("exact.nfo", "exact.nfo2", false),
            ("", "", true),
            ("", "x", false),
            ("**", "x", true),
            ("*a", "ba", true),
            ("*a", "ab", false),
            ("*ab", "aab", true),
            ("файл*", "Файл.txt", true),
        ] {
            assert_eq!(
                mask_matches(mask, name),
                expected,
                "{mask:?} against {name:?}"
            );
        }
    }

    #[test]
    fn character_classes() {
        for (mask, name, expected) in [
            ("*.r[0-9][0-9]", "x.r42", true),
            ("*.r[0-9][0-9]", "x.rar", false),
            ("[abc].txt", "b.txt", true),
            ("[abc].txt", "d.txt", false),
            ("[^abc].txt", "d.txt", true),
            ("[^abc].txt", "a.txt", false),
            ("[!abc].txt", "d.txt", true),
            ("[a-cx].txt", "x.txt", true),
            ("[a-c-].txt", "-.txt", true),
            ("[]].txt", "].txt", true),
            ("[A-Z]*", "release", true),
            ("file[", "file[", true),
            ("file[", "filex", false),
            ("[abc", "[abc", true),
        ] {
            assert_eq!(
                mask_matches(mask, name),
                expected,
                "{mask:?} against {name:?}"
            );
        }
    }

    #[test]
    fn escapes() {
        assert!(mask_matches(r"what\?.txt", "what?.txt"));
        assert!(!mask_matches(r"what\?.txt", "whatX.txt"));
        assert!(mask_matches(r"star\*", "star*"));
        assert!(!mask_matches(r"star\*", "starfish"));
        assert!(mask_matches(r"\[x\]", "[x]"));
        assert!(mask_matches(r"[\]]", "]"));
    }

    #[test]
    fn regular_expressions() {
        assert!(mask_matches("rx: .*(txt|log)$", "notes.TXT"));
        assert!(mask_matches("rx:^sample", "Sample.mkv"));
        assert!(!mask_matches("rx: .*(txt|log)$", "notes.nfo"));
        assert!(
            !mask_matches("rx: ([unclosed", "anything"),
            "an invalid expression matches nothing"
        );
    }

    #[test]
    fn many_stars_do_not_blow_up() {
        let mask = "*a".repeat(40);
        let name = "a".repeat(200) + "b";
        assert!(!mask_matches(&mask, &name));
    }

    #[test]
    fn skip_entries() {
        let entry = |pattern: &str, compare| SkipEntry {
            pattern: pattern.to_owned(),
            compare,
        };
        let file = SkipCandidate {
            name: "file.nfo",
            path: "/site/Sample/file.nfo",
            is_folder: false,
        };
        let folder = SkipCandidate {
            name: "Sample",
            path: "/site/Sample",
            is_folder: true,
        };

        assert!(entry("*.nfo", SkipCompare::FileName).matches(file));
        assert!(!entry("*.nfo", SkipCompare::FolderName).matches(file));
        assert!(entry("sample", SkipCompare::FolderName).matches(folder));
        assert!(!entry("sample", SkipCompare::FileName).matches(folder));
        assert!(entry("*/sample/*", SkipCompare::FilePath).matches(file));
        assert!(!entry("*/sample/*", SkipCompare::FolderPath).matches(file));
        assert!(entry("/site/*", SkipCompare::FolderPath).matches(folder));
        assert!(entry("sample", SkipCompare::Any).matches(folder));
        assert!(entry("*/sample/*", SkipCompare::Any).matches(file));
        assert!(!entry("*.rar", SkipCompare::Any).matches(file));
    }

    const ORDERINGS: [Option<Ordering>; 4] = [
        None,
        Some(Ordering::Less),
        Some(Ordering::Equal),
        Some(Ordering::Greater),
    ];
    const SIZES: [SizeTest; 5] = [
        SizeTest::Any,
        SizeTest::Smaller,
        SizeTest::Equal,
        SizeTest::Larger,
        SizeTest::Different,
    ];
    const DATES: [DateTest; 5] = [
        DateTest::Any,
        DateTest::Older,
        DateTest::Equal,
        DateTest::Newer,
        DateTest::Different,
    ];
    const KINDS: [TransferKind; 3] = [
        TransferKind::Download,
        TransferKind::Upload,
        TransferKind::SiteToSite,
    ];
    const ACTIONS: [RuleAction; 5] = [
        RuleAction::Ask,
        RuleAction::Overwrite,
        RuleAction::Skip,
        RuleAction::Resume,
        RuleAction::Rename,
    ];

    fn every_rule() -> Vec<Rule> {
        let mut rules = Vec::new();
        for size in SIZES {
            for date in DATES {
                for transfer in [None, Some(KINDS[0]), Some(KINDS[1]), Some(KINDS[2])] {
                    rules.push(Rule {
                        size,
                        date,
                        transfer,
                        action: RuleAction::Skip,
                    });
                }
            }
        }
        rules
    }

    fn every_situation() -> Vec<Existing> {
        let mut situations = Vec::new();
        for size in ORDERINGS {
            for date in ORDERINGS {
                for kind in KINDS {
                    situations.push(Existing { size, date, kind });
                }
            }
        }
        situations
    }

    /// The matching rule written a second, independent way: as the set of
    /// orderings each test accepts.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "a truth table, spelled out"
    )]
    fn accepted(
        any: bool,
        less: bool,
        equal: bool,
        greater: bool,
        order: Option<Ordering>,
    ) -> bool {
        match order {
            _ if any => true,
            None => false,
            Some(Ordering::Less) => less,
            Some(Ordering::Equal) => equal,
            Some(Ordering::Greater) => greater,
        }
    }

    #[test]
    fn every_rule_against_every_situation() {
        let rules = every_rule();
        let situations = every_situation();
        assert_eq!((rules.len(), situations.len()), (100, 48));

        for rule in &rules {
            for &existing in &situations {
                let size = match rule.size {
                    SizeTest::Any => accepted(true, false, false, false, existing.size),
                    SizeTest::Smaller => accepted(false, true, false, false, existing.size),
                    SizeTest::Equal => accepted(false, false, true, false, existing.size),
                    SizeTest::Larger => accepted(false, false, false, true, existing.size),
                    SizeTest::Different => accepted(false, true, false, true, existing.size),
                };
                let date = match rule.date {
                    DateTest::Any => accepted(true, false, false, false, existing.date),
                    DateTest::Older => accepted(false, true, false, false, existing.date),
                    DateTest::Equal => accepted(false, false, true, false, existing.date),
                    DateTest::Newer => accepted(false, false, false, true, existing.date),
                    DateTest::Different => accepted(false, true, false, true, existing.date),
                };
                let kind = rule.transfer.is_none() || rule.transfer == Some(existing.kind);
                assert_eq!(
                    rule.matches(existing),
                    size && date && kind,
                    "{rule:?} against {existing:?}"
                );
            }
        }
    }

    #[test]
    fn every_action_is_returned_for_every_situation() {
        for action in ACTIONS {
            for &existing in &every_situation() {
                // A catch-all rule returns its action...
                let rules = TransferRules {
                    rules: vec![Rule {
                        action,
                        ..Rule::default()
                    }],
                    ..TransferRules::default()
                };
                assert_eq!(rules.decide(existing), action);
                // ...and with no rules the fallback does.
                let rules = TransferRules {
                    no_match: action,
                    ..TransferRules::default()
                };
                assert_eq!(rules.decide(existing), action);
            }
        }
    }

    #[test]
    fn the_first_matching_rule_wins() {
        use Ordering::{Equal, Greater, Less};
        let rules = TransferRules {
            rules: vec![
                Rule {
                    size: SizeTest::Smaller,
                    action: RuleAction::Resume,
                    ..Rule::default()
                },
                Rule {
                    size: SizeTest::Equal,
                    date: DateTest::Older,
                    action: RuleAction::Overwrite,
                    ..Rule::default()
                },
                Rule {
                    size: SizeTest::Equal,
                    action: RuleAction::Skip,
                    ..Rule::default()
                },
                Rule {
                    transfer: Some(TransferKind::SiteToSite),
                    action: RuleAction::Rename,
                    ..Rule::default()
                },
            ],
            no_match: RuleAction::Ask,
            ..TransferRules::default()
        };
        let situation = |size, date, kind| Existing {
            size: Some(size),
            date: Some(date),
            kind,
        };
        assert_eq!(
            rules.decide(situation(Less, Greater, TransferKind::Download)),
            RuleAction::Resume
        );
        assert_eq!(
            rules.decide(situation(Equal, Less, TransferKind::Download)),
            RuleAction::Overwrite
        );
        assert_eq!(
            rules.decide(situation(Equal, Greater, TransferKind::Upload)),
            RuleAction::Skip
        );
        assert_eq!(
            rules.decide(situation(Greater, Equal, TransferKind::SiteToSite)),
            RuleAction::Rename
        );
        assert_eq!(
            rules.decide(situation(Greater, Equal, TransferKind::Upload)),
            RuleAction::Ask
        );
        // Unknown size: only rules that do not look at it can match.
        let unknown = Existing {
            size: None,
            date: None,
            kind: TransferKind::SiteToSite,
        };
        assert_eq!(rules.decide(unknown), RuleAction::Rename);
    }

    #[test]
    fn covering_agrees_with_matching_over_every_pair() {
        // `a.covers(b)` must hold exactly when everything `b` matches, with
        // all facts known, `a` matches too.
        let rules = every_rule();
        let known: Vec<Existing> = every_situation()
            .into_iter()
            .filter(|e| e.size.is_some() && e.date.is_some())
            .collect();
        for a in &rules {
            for b in &rules {
                let implied = known
                    .iter()
                    .all(|&existing| !b.matches(existing) || a.matches(existing));
                assert_eq!(a.covers(b), implied, "{a:?} covers {b:?}");
            }
        }
    }

    #[test]
    fn unreachable_rules_are_found() {
        let rules = TransferRules {
            rules: vec![
                Rule {
                    size: SizeTest::Different,
                    ..Rule::default()
                },
                Rule {
                    size: SizeTest::Smaller,
                    ..Rule::default()
                },
                Rule {
                    size: SizeTest::Equal,
                    ..Rule::default()
                },
                Rule::default(),
                Rule {
                    date: DateTest::Newer,
                    ..Rule::default()
                },
            ],
            ..TransferRules::default()
        };
        assert_eq!(rules.unreachable(), [1, 4]);
        assert!(TransferRules::default().unreachable().is_empty());
    }

    #[test]
    fn selective_lists() {
        let list = |masks: &[&str], action| MaskList {
            masks: masks.iter().map(|m| (*m).to_owned()).collect(),
            action,
        };
        let only = list(&["*.sfv", "*.nfo"], SelectiveAction::Transfer);
        assert!(only.allows("a.sfv") && !only.allows("a.rar"));
        let except = list(&["*.nfo"], SelectiveAction::Skip);
        assert!(except.allows("a.rar") && !except.allows("a.nfo"));
        assert!(list(&[], SelectiveAction::Transfer).allows("anything"));
        assert!(
            !list(&[], SelectiveAction::Skip).allows("anything"),
            "an empty Skip list skips everything"
        );
    }

    #[test]
    fn rules_round_trip_through_a_file() {
        let rules = TransferRules {
            rules: vec![
                Rule {
                    size: SizeTest::Smaller,
                    date: DateTest::Any,
                    transfer: None,
                    action: RuleAction::Resume,
                },
                Rule {
                    size: SizeTest::Equal,
                    date: DateTest::Newer,
                    transfer: Some(TransferKind::SiteToSite),
                    action: RuleAction::Skip,
                },
            ],
            on_error: ErrorAction::UseRules,
            rollback_kb: 4,
            ..TransferRules::default()
        };
        let text = toml::to_string(&rules).unwrap();
        assert!(text.contains("transfer = \"site-to-site\""), "{text}");
        assert_eq!(toml::from_str::<TransferRules>(&text).unwrap(), rules);
    }
}
