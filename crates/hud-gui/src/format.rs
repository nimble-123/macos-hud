//! Numbers, sizes, times and paths as the UI shows them.

use std::path::Path;

use hud_domain::usage::{CostEstimate, ModelId};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::i18n::Language;

/// `38,2 M` or `38.2M`: one decimal, units k, M, B.
pub(crate) fn compact(value: u64, language: Language) -> String {
    let (scaled, unit) = match value {
        0..1_000 => return value.to_string(),
        1_000..1_000_000 => (value / 100, "k"),
        1_000_000..1_000_000_000 => (value / 100_000, "M"),
        _ => (value / 100_000_000, "B"),
    };
    let (whole, tenth) = (scaled / 10, scaled % 10);
    match language {
        Language::De => format!("{whole},{tenth} {}", if unit == "B" { "Mrd" } else { unit }),
        Language::En => format!("{whole}.{tenth}{unit}"),
    }
}

/// `41,20 $` or `$41.20`.
pub(crate) fn money(cost: CostEstimate, language: Language) -> String {
    let cents = (cost.micro_usd + 5_000) / 10_000;
    let (dollars, rest) = (cents / 100, cents % 100);
    match language {
        Language::De => format!("{},{rest:02} $", count(dollars, language)),
        Language::En => format!("${}.{rest:02}", count(dollars, language)),
    }
}

/// Digits grouped by thousands.
pub(crate) fn count(value: u64, language: Language) -> String {
    let separator = match language {
        Language::De => '.',
        Language::En => ',',
    };
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(digit);
    }
    out
}

/// `31 %`, or `<1 %` for anything above zero but below one percent.
pub(crate) fn percent(permille: u16) -> String {
    match permille {
        0 => "0 %".to_owned(),
        1..5 => "<1 %".to_owned(),
        _ => format!("{} %", (permille + 5) / 10),
    }
}

/// `9,8 GB` or `9.8 GB` (binary gigabytes, as Activity Monitor shows them).
pub(crate) fn gigabytes(bytes: u64, language: Language) -> String {
    let tenths = bytes / (1024 * 1024 * 1024 / 10);
    let (whole, tenth) = (tenths / 10, tenths % 10);
    match language {
        Language::De => format!("{whole},{tenth} GB"),
        Language::En => format!("{whole}.{tenth} GB"),
    }
}

/// `2 h 14 min`, `14 min` or `45 s`.
/// `61,2` of 1,000,000 bytes, as Homebrew counts them.
pub(crate) fn megabytes(bytes: u64, language: Language) -> String {
    let tenths = bytes / 100_000;
    let separator = match language {
        Language::De => ',',
        Language::En => '.',
    };
    format!("{}{separator}{}", tenths / 10, tenths % 10)
}

pub(crate) fn duration(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3_600, seconds % 3_600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} s"),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}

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

/// Local time; with the date when it is not the day of `now`.
pub(crate) fn clock(at: Timestamp, now: Timestamp, zone: &TimeZone, language: Language) -> String {
    let local = at.to_zoned(zone.clone());
    if local.date() == now.to_zoned(zone.clone()).date() {
        return local.strftime("%H:%M").to_string();
    }
    date_time(at, zone, language)
}

/// `23.12. 12:41` or `12/23 12:41`.
pub(crate) fn date_time(at: Timestamp, zone: &TimeZone, language: Language) -> String {
    let format = match language {
        Language::De => "%d.%m. %H:%M",
        Language::En => "%m/%d %H:%M",
    };
    at.to_zoned(zone.clone()).strftime(format).to_string()
}

/// `17.10.2026` or `2026-10-17`.
pub(crate) fn date(date: jiff::civil::Date, language: Language) -> String {
    let format = match language {
        Language::De => "%d.%m.%Y",
        Language::En => "%Y-%m-%d",
    };
    date.strftime(format).to_string()
}

/// `plus` → `Plus`.
pub(crate) fn title_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// `Opus 5.5` from `claude-opus-5-5`, `Haiku 4.5` from `claude-haiku-4-5-20251001`,
/// `GPT-5.6 Luna` from `gpt-5.6-luna`.
pub(crate) fn model_name(model: &ModelId) -> String {
    if let Some(rest) = model.as_str().strip_prefix("gpt-") {
        let mut parts = rest.split('-');
        let version = parts.next().unwrap_or_default();
        let words: Vec<String> = parts.map(title_case).collect();
        return [format!("GPT-{version}")]
            .into_iter()
            .chain(words)
            .collect::<Vec<_>>()
            .join(" ");
    }
    let mut parts = model.as_str().trim_start_matches("claude-").split('-');
    let name = title_case(parts.next().unwrap_or_default());
    // A date suffix has eight digits; version parts are short.
    let version: Vec<&str> = parts.filter(|part| part.len() < 4).collect();
    if version.is_empty() {
        name
    } else {
        format!("{name} {}", version.join("."))
    }
}

/// `path` with the home directory written as `~`.
pub(crate) fn tilde(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if home.as_os_str().is_empty() || rest.as_os_str().is_empty() => {
            path.display().to_string()
        }
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(compact(192_940_000, Language::De), "192,9 M");
        assert_eq!(compact(1_200, Language::En), "1.2k");
        assert_eq!(count(1_234_567, Language::De), "1.234.567");
        assert_eq!(percent(3), "<1 %");
        assert_eq!(percent(714), "71 %");
        assert_eq!(gigabytes(17_179_869_184, Language::De), "16,0 GB");
    }

    #[test]
    fn tilde_replaces_only_the_home_directory() {
        let home = Path::new("/Users/me");
        assert_eq!(tilde(Path::new("/Users/me/oss"), home), "~/oss");
        assert_eq!(tilde(Path::new("/Users/other"), home), "/Users/other");
        assert_eq!(tilde(home, home), "/Users/me");
    }

    #[test]
    fn model_name_drops_vendor_prefix_and_date() {
        let name = |id: &str| ModelId::try_from(id.to_owned()).map(|id| model_name(&id));
        assert_eq!(
            name("claude-haiku-4-5-20251001").as_deref(),
            Ok("Haiku 4.5")
        );
        assert_eq!(name("gpt-5.6-luna").as_deref(), Ok("GPT-5.6 Luna"));
    }
}
