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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn german_locales_select_german() {
        for locale in ["de", "de-DE", "de_AT.UTF-8", "DE-ch"] {
            assert_eq!(Language::from_locale(locale), Language::De, "{locale}");
        }
    }

    #[test]
    fn other_locales_fall_back_to_english() {
        for locale in ["en-US", "fr-FR", "", "C"] {
            assert_eq!(Language::from_locale(locale), Language::En, "{locale}");
        }
    }
}
