//! Numbers, sizes, times and paths as the UI shows them.

pub(crate) use hud_display::format::*;

use crate::i18n::{Language, Texts as _};

/// `gerade eben`, `vor 3 min`, `vor 2 h` or `vor 4 T`.
pub(crate) fn ago(seconds: u64, language: Language) -> String {
    let (key, count) = match seconds {
        0..60 => return language.t("ago-now"),
        60..3_600 => ("ago-minutes", seconds / 60),
        3_600..86_400 => ("ago-hours", seconds / 3_600),
        _ => ("ago-days", seconds / 86_400),
    };
    language.ta(key, &[("count", &count.to_string())])
}
