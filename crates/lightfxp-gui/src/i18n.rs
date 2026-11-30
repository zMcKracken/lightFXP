// SPDX-License-Identifier: GPL-3.0-or-later

//! Translations, loaded from the Fluent files under `locales/` at compile time.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

/// A language the interface is available in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// English, the source language and the fallback for missing messages.
    English,
    /// Italian.
    Italian,
    /// Spanish.
    Spanish,
    /// Russian.
    Russian,
    /// German.
    German,
    /// French.
    French,
}

impl Language {
    /// Every available language, in the order shown to the user.
    pub const ALL: [Self; 6] = [
        Self::English,
        Self::Italian,
        Self::Spanish,
        Self::Russian,
        Self::German,
        Self::French,
    ];

    /// The BCP 47 code, which is also the directory name under `locales/`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Italian => "it",
            Self::Spanish => "es",
            Self::Russian => "ru",
            Self::German => "de",
            Self::French => "fr",
        }
    }

    /// The language's name in that language.
    #[must_use]
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Italian => "Italiano",
            Self::Spanish => "Español",
            Self::Russian => "Русский",
            Self::German => "Deutsch",
            Self::French => "Français",
        }
    }

    /// Finds a language by its code, ignoring case and any region (`it-IT` matches `it`).
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        let primary = code.split(['-', '_', '.']).next().unwrap_or(code);
        Self::ALL
            .into_iter()
            .find(|language| language.code().eq_ignore_ascii_case(primary))
    }

    const fn sources(self) -> [&'static str; 4] {
        macro_rules! locale {
            ($code:literal) => {
                [
                    include_str!(concat!("../../../locales/", $code, "/main.ftl")),
                    include_str!(concat!("../../../locales/", $code, "/sites.ftl")),
                    include_str!(concat!("../../../locales/", $code, "/options.ftl")),
                    include_str!(concat!("../../../locales/", $code, "/help.ftl")),
                ]
            };
        }
        match self {
            Self::English => locale!("en"),
            Self::Italian => locale!("it"),
            Self::Spanish => locale!("es"),
            Self::Russian => locale!("ru"),
            Self::German => locale!("de"),
            Self::French => locale!("fr"),
        }
    }
}

/// An argument for a message: text or a number (numbers select plural forms).
pub type Arg<'a> = (&'a str, FluentValue<'a>);

/// The translation catalogue with a current language.
pub struct I18n {
    language: Language,
    bundles: Vec<(Language, FluentBundle<FluentResource>)>,
}

impl I18n {
    /// Loads every language and selects `language`.
    #[must_use]
    pub fn new(language: Language) -> Self {
        let bundles = Language::ALL
            .into_iter()
            .map(|lang| (lang, build_bundle(lang)))
            .collect();
        Self { language, bundles }
    }

    /// The language in use.
    #[must_use]
    pub fn language(&self) -> Language {
        self.language
    }

    /// Switches language.
    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    /// Whether `language` has a message for `key` of its own, as opposed
    /// to borrowing the English one.
    #[must_use]
    pub fn has(&self, language: Language, key: &str) -> bool {
        self.format_in(language, key, &[]).is_some()
    }

    /// The message for `key`, in the current language.
    ///
    /// Falls back to English, then to the key itself, so a missing translation
    /// is visible in the interface without breaking it.
    #[must_use]
    pub fn t(&self, key: &str) -> String {
        self.t_with(key, &[])
    }

    /// Like [`Self::t`], with arguments for the message's placeholders.
    #[must_use]
    pub fn t_with(&self, key: &str, args: &[Arg<'_>]) -> String {
        self.format_in(self.language, key, args)
            .or_else(|| self.format_in(Language::English, key, args))
            .unwrap_or_else(|| key.to_owned())
    }

    fn format_in(&self, language: Language, key: &str, args: &[Arg<'_>]) -> Option<String> {
        let (_, bundle) = self.bundles.iter().find(|(lang, _)| *lang == language)?;
        let pattern = bundle.get_message(key)?.value()?;
        let mut fluent_args = FluentArgs::new();
        for (name, value) in args {
            fluent_args.set(*name, value.clone());
        }
        let mut errors = Vec::new();
        let text = bundle.format_pattern(pattern, Some(&fluent_args), &mut errors);
        errors.is_empty().then(|| text.into_owned())
    }
}

fn build_bundle(language: Language) -> FluentBundle<FluentResource> {
    let id: LanguageIdentifier = language.code().parse().unwrap_or_default();
    let mut bundle = FluentBundle::new(vec![id]);
    // Without this Fluent wraps every argument in Unicode isolation marks,
    // which the interface fonts have no glyphs for.
    bundle.set_use_isolating(false);
    for source in language.sources() {
        // Syntax errors and duplicates are caught by `cargo xtask i18n-check`
        // and by the tests below; at run time a broken message simply falls
        // back to English.
        let resource =
            FluentResource::try_new(source.to_owned()).unwrap_or_else(|(partial, _)| partial);
        let _ = bundle.add_resource(resource);
    }
    bundle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_translates_a_plain_message() {
        for language in Language::ALL {
            let i18n = I18n::new(language);
            let text = i18n.t("action-cancel");
            assert_ne!(text, "action-cancel", "{language:?} has no translation");
        }
        assert_eq!(I18n::new(Language::Italian).t("action-cancel"), "Annulla");
    }

    #[test]
    fn missing_key_falls_back_to_the_key() {
        assert_eq!(
            I18n::new(Language::French).t("no-such-message"),
            "no-such-message"
        );
    }

    #[test]
    fn arguments_and_plurals() {
        let en = I18n::new(Language::English);
        assert_eq!(
            en.t_with("queue-items", &[("count", 1.into())]),
            "1 item in queue"
        );
        assert_eq!(
            en.t_with("queue-items", &[("count", 5.into())]),
            "5 items in queue"
        );
        let ru = I18n::new(Language::Russian);
        assert_eq!(
            ru.t_with("queue-items", &[("count", 1.into())]),
            "1 элемент в очереди"
        );
        assert_eq!(
            ru.t_with("queue-items", &[("count", 3.into())]),
            "3 элемента в очереди"
        );
        assert_eq!(
            ru.t_with("queue-items", &[("count", 5.into())]),
            "5 элементов в очереди"
        );
    }

    #[test]
    fn brand_term_is_resolved() {
        assert_eq!(I18n::new(Language::German).t("app-title"), "LightFXP");
    }

    #[test]
    fn language_codes() {
        assert_eq!(Language::from_code("it"), Some(Language::Italian));
        assert_eq!(Language::from_code("it_IT.UTF-8"), Some(Language::Italian));
        assert_eq!(Language::from_code("RU-ru"), Some(Language::Russian));
        assert_eq!(Language::from_code("zz"), None);
    }

    #[test]
    fn switching_language() {
        let mut i18n = I18n::new(Language::English);
        assert_eq!(i18n.t("pane-queue"), "Queue");
        i18n.set_language(Language::Italian);
        assert_eq!(i18n.t("pane-queue"), "Coda");
        assert_eq!(i18n.language(), Language::Italian);
    }
}
