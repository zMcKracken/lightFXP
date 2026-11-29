// SPDX-License-Identifier: GPL-3.0-or-later

//! Consistency check for the Fluent translation files under `locales/`.
//!
//! Layout: `locales/<lang>/*.ftl`. English is the source locale; every other
//! locale must define exactly the same message ids, file by file.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use fluent_syntax::ast::Entry;
use fluent_syntax::parser;

/// The locale every other one is compared against.
pub(crate) const SOURCE_LOCALE: &str = "en";

/// Locales that must be present and complete.
pub(crate) const REQUIRED_LOCALES: [&str; 6] = ["en", "it", "es", "ru", "de", "fr"];

/// Message ids per file name, for one locale.
type LocaleIds = BTreeMap<String, BTreeSet<String>>;

/// Runs the check on a `locales/` directory and reports every problem found.
pub(crate) fn check(locales_dir: &Path) -> Result<(), String> {
    let mut locales = BTreeMap::new();
    let mut problems = Vec::new();

    for lang in REQUIRED_LOCALES {
        let dir = locales_dir.join(lang);
        if !dir.is_dir() {
            problems.push(format!(
                "{lang}: locale directory {} is missing",
                dir.display()
            ));
            continue;
        }
        match load_locale(&dir) {
            Ok(ids) => {
                locales.insert(lang.to_owned(), ids);
            }
            Err(errors) => problems.extend(errors.into_iter().map(|e| format!("{lang}: {e}"))),
        }
    }

    problems.extend(compare(&locales));

    if problems.is_empty() {
        let messages: usize = locales
            .get(SOURCE_LOCALE)
            .map_or(0, |files| files.values().map(BTreeSet::len).sum());
        println!(
            "i18n-check: {} locales, {messages} messages each, all consistent",
            locales.len()
        );
        Ok(())
    } else {
        let mut report = format!("{} translation problem(s):", problems.len());
        for problem in &problems {
            let _ = write!(report, "\n  - {problem}");
        }
        Err(report)
    }
}

/// Parses every `.ftl` file of one locale directory.
fn load_locale(dir: &Path) -> Result<LocaleIds, Vec<String>> {
    let mut ids = LocaleIds::new();
    let mut errors = Vec::new();

    let entries =
        fs::read_dir(dir).map_err(|e| vec![format!("cannot read {}: {e}", dir.display())])?;
    for entry in entries {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(e) => {
                errors.push(format!("cannot read an entry of {}: {e}", dir.display()));
                continue;
            }
        };
        if path.extension().is_none_or(|ext| ext != "ftl") {
            continue;
        }
        let file_name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match fs::read_to_string(&path) {
            Ok(source) => match message_ids(&source) {
                Ok(file_ids) => {
                    ids.insert(file_name, file_ids);
                }
                Err(e) => errors.push(format!("{file_name}: {e}")),
            },
            Err(e) => errors.push(format!("{file_name}: cannot read: {e}")),
        }
    }

    if errors.is_empty() {
        Ok(ids)
    } else {
        Err(errors)
    }
}

/// Extracts the message ids of one Fluent source, rejecting syntax errors and duplicates.
pub(crate) fn message_ids(source: &str) -> Result<BTreeSet<String>, String> {
    let resource = parser::parse(source).map_err(|(_, errors)| {
        let first = errors
            .first()
            .map_or_else(|| "unknown".to_owned(), ToString::to_string);
        format!("{} syntax error(s), first: {first}", errors.len())
    })?;

    let mut ids = BTreeSet::new();
    for entry in &resource.body {
        if let Entry::Message(message) = entry
            && !ids.insert(message.id.name.to_owned())
        {
            return Err(format!("duplicate message id `{}`", message.id.name));
        }
    }
    Ok(ids)
}

/// Compares every locale against the source locale and describes the differences.
pub(crate) fn compare(locales: &BTreeMap<String, LocaleIds>) -> Vec<String> {
    let Some(source) = locales.get(SOURCE_LOCALE) else {
        return vec![format!(
            "source locale `{SOURCE_LOCALE}` could not be loaded"
        )];
    };
    let empty = BTreeSet::new();
    let mut problems = Vec::new();

    for (lang, files) in locales {
        if lang == SOURCE_LOCALE {
            continue;
        }
        let file_names: BTreeSet<&String> = source.keys().chain(files.keys()).collect();
        for file in file_names {
            let expected = source.get(file).unwrap_or(&empty);
            let actual = files.get(file).unwrap_or(&empty);
            for id in expected.difference(actual) {
                problems.push(format!("{lang}/{file}: missing `{id}`"));
            }
            for id in actual.difference(expected) {
                problems.push(format!(
                    "{lang}/{file}: `{id}` does not exist in `{SOURCE_LOCALE}`"
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locale(files: &[(&str, &[&str])]) -> LocaleIds {
        files
            .iter()
            .map(|(file, ids)| {
                (
                    (*file).to_owned(),
                    ids.iter().map(|id| (*id).to_owned()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn extracts_message_ids_and_ignores_terms_and_comments() {
        let ids = message_ids("# comment\n-brand = LightFXP\nhello = Hello\nbye = Bye { $name }\n")
            .unwrap();
        assert_eq!(ids, BTreeSet::from(["bye".to_owned(), "hello".to_owned()]));
    }

    #[test]
    fn rejects_syntax_errors() {
        assert!(message_ids("this is not fluent\n").is_err());
    }

    #[test]
    fn rejects_duplicate_ids() {
        let error = message_ids("a = one\na = two\n").unwrap_err();
        assert!(error.contains("duplicate message id `a`"), "{error}");
    }

    #[test]
    fn identical_locales_have_no_problems() {
        let locales = BTreeMap::from([
            ("en".to_owned(), locale(&[("main.ftl", &["a", "b"])])),
            ("it".to_owned(), locale(&[("main.ftl", &["a", "b"])])),
        ]);
        assert_eq!(compare(&locales), Vec::<String>::new());
    }

    #[test]
    fn reports_missing_and_extra_ids() {
        let locales = BTreeMap::from([
            ("en".to_owned(), locale(&[("main.ftl", &["a", "b"])])),
            ("it".to_owned(), locale(&[("main.ftl", &["a", "c"])])),
        ]);
        assert_eq!(
            compare(&locales),
            vec![
                "it/main.ftl: missing `b`",
                "it/main.ftl: `c` does not exist in `en`"
            ]
        );
    }

    #[test]
    fn reports_a_whole_missing_file() {
        let locales = BTreeMap::from([
            (
                "en".to_owned(),
                locale(&[("main.ftl", &["a"]), ("sites.ftl", &["s"])]),
            ),
            ("ru".to_owned(), locale(&[("main.ftl", &["a"])])),
        ]);
        assert_eq!(compare(&locales), vec!["ru/sites.ftl: missing `s`"]);
    }

    #[test]
    fn missing_source_locale_is_a_problem() {
        let locales = BTreeMap::from([("it".to_owned(), locale(&[("main.ftl", &["a"])]))]);
        assert_eq!(compare(&locales).len(), 1);
    }

    #[test]
    fn repository_locales_are_consistent() {
        let locales_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../locales");
        check(&locales_dir).unwrap();
    }
}
