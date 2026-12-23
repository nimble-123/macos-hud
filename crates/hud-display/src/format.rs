//! Numbers, sizes, times and paths as the UI shows them.

use std::path::Path;

use hud_domain::usage::{CostEstimate, ModelId};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::Language;

/// `38,2 M` or `38.2M`: one decimal, units k, M, B.
#[must_use]
pub fn compact(value: u64, language: Language) -> String {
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
#[must_use]
pub fn money(cost: CostEstimate, language: Language) -> String {
    let cents = (cost.micro_usd + 5_000) / 10_000;
    let (dollars, rest) = (cents / 100, cents % 100);
    match language {
        Language::De => format!("{},{rest:02} $", count(dollars, language)),
        Language::En => format!("${}.{rest:02}", count(dollars, language)),
    }
}

/// Digits grouped by thousands.
#[must_use]
pub fn count(value: u64, language: Language) -> String {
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
#[must_use]
pub fn percent(permille: u16) -> String {
    match permille {
        0 => "0 %".to_owned(),
        1..5 => "<1 %".to_owned(),
        _ => format!("{} %", (permille + 5) / 10),
    }
}

/// `9,8 GB` or `9.8 GB` (binary gigabytes, as Activity Monitor shows them).
#[must_use]
pub fn gigabytes(bytes: u64, language: Language) -> String {
    let tenths = bytes / (1024 * 1024 * 1024 / 10);
    let (whole, tenth) = (tenths / 10, tenths % 10);
    match language {
        Language::De => format!("{whole},{tenth} GB"),
        Language::En => format!("{whole}.{tenth} GB"),
    }
}

/// `61,2` of 1,000,000 bytes, as Homebrew counts them.
#[must_use]
pub fn megabytes(bytes: u64, language: Language) -> String {
    let tenths = bytes / 100_000;
    let separator = match language {
        Language::De => ',',
        Language::En => '.',
    };
    format!("{}{separator}{}", tenths / 10, tenths % 10)
}

/// `2 h 14 min`, `14 min` or `45 s`.
#[must_use]
pub fn duration(seconds: u64) -> String {
    let (hours, minutes) = (seconds / 3_600, seconds % 3_600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds} s"),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Local time; with the date when it is not the day of `now`.
#[must_use]
pub fn clock(at: Timestamp, now: Timestamp, zone: &TimeZone, language: Language) -> String {
    let local = at.to_zoned(zone.clone());
    if local.date() == now.to_zoned(zone.clone()).date() {
        return local.strftime("%H:%M").to_string();
    }
    date_time(at, zone, language)
}

/// `23.12. 12:41` or `12/23 12:41`.
#[must_use]
pub fn date_time(at: Timestamp, zone: &TimeZone, language: Language) -> String {
    let format = match language {
        Language::De => "%d.%m. %H:%M",
        Language::En => "%m/%d %H:%M",
    };
    at.to_zoned(zone.clone()).strftime(format).to_string()
}

/// `17.10.2026` or `2026-10-17`.
#[must_use]
pub fn date(date: jiff::civil::Date, language: Language) -> String {
    let format = match language {
        Language::De => "%d.%m.%Y",
        Language::En => "%Y-%m-%d",
    };
    date.strftime(format).to_string()
}

/// `plus` → `Plus`.
#[must_use]
pub fn title_case(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// `Opus 5.5` from `claude-opus-5-5`, `Haiku 4.5` from `claude-haiku-4-5-20251001`,
/// `GPT-5.6 Luna` from `gpt-5.6-luna`.
#[must_use]
pub fn model_name(model: &ModelId) -> String {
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
#[must_use]
pub fn tilde(path: &Path, home: &Path) -> String {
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
    fn compact_numbers_follow_the_language() {
        assert_eq!(compact(999, Language::De), "999");
        assert_eq!(compact(38_240_000, Language::De), "38,2 M");
        assert_eq!(compact(38_240_000, Language::En), "38.2M");
        assert_eq!(compact(12_345, Language::En), "12.3k");
        assert_eq!(compact(2_500_000_000, Language::De), "2,5 Mrd");
    }

    #[test]
    fn money_rounds_to_cents_and_groups_thousands() {
        let cost = |micro_usd| CostEstimate {
            micro_usd,
            prices_as_of: hud_domain::usage::PRICES_AS_OF,
        };
        assert_eq!(money(cost(41_204_999), Language::De), "41,20 $");
        assert_eq!(money(cost(41_205_000), Language::En), "$41.21");
        assert_eq!(money(cost(1_234_000_000), Language::En), "$1,234.00");
        assert_eq!(money(cost(1_234_000_000), Language::De), "1.234,00 $");
    }

    #[test]
    fn counts_are_grouped() {
        assert_eq!(count(1_234_567, Language::De), "1.234.567");
        assert_eq!(count(1_537, Language::En), "1,537");
        assert_eq!(count(12, Language::En), "12");
    }

    #[test]
    fn small_shares_are_shown_as_below_one_percent() {
        assert_eq!(percent(0), "0 %");
        assert_eq!(percent(3), "<1 %");
        assert_eq!(percent(305), "31 %");
    }

    #[test]
    fn sizes_use_the_units_of_their_source() {
        assert_eq!(gigabytes(17_179_869_184, Language::De), "16,0 GB");
        assert_eq!(megabytes(61_240_000, Language::En), "61.2");
    }

    #[test]
    fn durations_use_the_largest_sensible_units() {
        assert_eq!(duration(45), "45 s");
        assert_eq!(duration(14 * 60), "14 min");
        assert_eq!(duration(134 * 60), "2 h 14 min");
    }

    #[test]
    fn tilde_replaces_only_the_home_directory() {
        let home = Path::new("/Users/me");
        assert_eq!(tilde(Path::new("/Users/me/oss"), home), "~/oss");
        assert_eq!(tilde(Path::new("/Users/other"), home), "/Users/other");
        assert_eq!(tilde(home, home), "/Users/me");
    }

    #[test]
    fn model_names_are_short_and_drop_vendor_and_date() {
        let name = |id: &str| {
            let id = ModelId::try_from(id.to_owned()).expect("BUG: valid id");
            model_name(&id)
        };
        assert_eq!(name("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(name("claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(name("claude-opus-4-20250514"), "Opus 4");
        assert_eq!(name("gpt-5.6-luna"), "GPT-5.6 Luna");
        assert_eq!(name("gpt-5-codex"), "GPT-5 Codex");
    }
}
