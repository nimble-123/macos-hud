//! UI texts from Fluent resources in `locales/{de,en}/hud.ftl`.

use std::borrow::Cow;
use std::collections::HashMap;

use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{LanguageIdentifier, Loader, langid, static_loader};
pub use hud_display::Language;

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

fn id(language: Language) -> &'static LanguageIdentifier {
    match language {
        Language::De => &DE,
        Language::En => &EN,
    }
}

/// Texts of the window in a language.
pub(crate) trait Texts: Copy {
    /// Text for a message id.
    fn t(self, message: &str) -> String;

    /// Text for a message id with named string arguments.
    fn ta(self, message: &str, args: &[(&'static str, &str)]) -> String;

    /// Text for a message id whose `$count` selects the plural form.
    fn tc(self, message: &str, count: usize) -> String;
}

impl Texts for Language {
    fn t(self, message: &str) -> String {
        LOCALES.lookup(id(self), message)
    }

    fn ta(self, message: &str, args: &[(&'static str, &str)]) -> String {
        let args: HashMap<Cow<'static, str>, FluentValue<'_>> = args
            .iter()
            .map(|(name, value)| (Cow::Borrowed(*name), FluentValue::from(*value)))
            .collect();
        LOCALES.lookup_with_args(id(self), message, &args)
    }

    fn tc(self, message: &str, count: usize) -> String {
        // Plural forms only differ for small numbers; large ones are passed
        // as text so they keep the digit grouping of the language.
        if count >= 1_000 {
            let count = u64::try_from(count).unwrap_or(u64::MAX);
            return self.ta(message, &[("count", &crate::format::count(count, self))]);
        }
        let args: HashMap<Cow<'static, str>, FluentValue<'_>> =
            HashMap::from([(Cow::Borrowed("count"), FluentValue::from(count))]);
        LOCALES.lookup_with_args(id(self), message, &args)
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
}
