//! UI texts from Fluent resources in `locales/{de,en}/hud.ftl`.

use std::borrow::Cow;
use std::collections::HashMap;

use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{LanguageIdentifier, Loader, langid, static_loader};

static_loader! {
    static LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        // Isolation marks are only needed for mixed writing directions.
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

static DE: LanguageIdentifier = langid!("de");
static EN: LanguageIdentifier = langid!("en");

/// UI language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// German.
    De,
    /// English, also the fallback.
    #[default]
    En,
}

impl Language {
    /// Picks the language from a BCP 47 locale such as `de-DE` or `en_US.UTF-8`.
    #[must_use]
    pub fn from_locale(locale: &str) -> Self {
        let primary = locale.split(['-', '_', '.']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("de") {
            Self::De
        } else {
            Self::En
        }
    }

    fn id(self) -> &'static LanguageIdentifier {
        match self {
            Self::De => &DE,
            Self::En => &EN,
        }
    }

    /// Text for a message id.
    pub(crate) fn t(self, message: &str) -> String {
        LOCALES.lookup(self.id(), message)
    }

    /// Text for a message id with named string arguments.
    pub(crate) fn ta(self, message: &str, args: &[(&'static str, &str)]) -> String {
        let args: HashMap<Cow<'static, str>, FluentValue<'_>> = args
            .iter()
            .map(|(name, value)| (Cow::Borrowed(*name), FluentValue::from(*value)))
            .collect();
        LOCALES.lookup_with_args(self.id(), message, &args)
    }

    /// Text for a message id whose `$count` selects the plural form.
    pub(crate) fn tc(self, message: &str, count: usize) -> String {
        // Plural forms only differ for small numbers; large ones are passed
        // as text so they keep the digit grouping of the language.
        if count >= 1_000 {
            let count = u64::try_from(count).unwrap_or(u64::MAX);
            return self.ta(message, &[("count", &crate::format::count(count, self))]);
        }
        let args: HashMap<Cow<'static, str>, FluentValue<'_>> =
            HashMap::from([(Cow::Borrowed("count"), FluentValue::from(count))]);
        LOCALES.lookup_with_args(self.id(), message, &args)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn ids(source: &str) -> BTreeSet<&str> {
        source
            .lines()
            .filter(|line| line.starts_with(|c: char| c.is_ascii_lowercase()))
            .filter_map(|line| line.split_once(" =").map(|(id, _)| id))
            .collect()
    }

    #[test]
    fn both_languages_define_the_same_messages() {
        let de = ids(include_str!("../locales/de/hud.ftl"));
        let en = ids(include_str!("../locales/en/hud.ftl"));
        assert_eq!(de, en);
    }

    #[test]
    fn counted_messages_use_plural_forms_and_grouping() {
        assert_eq!(Language::De.tc("repo-count", 1), "1 Repo");
        assert_eq!(Language::De.tc("repo-count", 72), "72 Repos");
        assert_eq!(
            Language::De.tc("ai-responses-count", 1751),
            "1.751 Antworten"
        );
        assert_eq!(
            Language::En.tc("ai-responses-count", 1751),
            "1,751 responses"
        );
    }

    #[test]
    fn locale_picks_german_and_falls_back_to_english() {
        assert_eq!(Language::from_locale("de_DE.UTF-8"), Language::De);
        assert_eq!(Language::from_locale("fr-FR"), Language::En);
    }
}
