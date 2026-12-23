//! Texts of the Log section.

pub(crate) use hud_display::log::{Filter, LogView, output, visible};

/// Message id of a filter's name.
pub(crate) fn filter_name(filter: Filter) -> &'static str {
    match filter {
        Filter::All => "log-filter-all",
        Filter::Auto => "log-filter-auto",
        Filter::Manual => "log-filter-manual",
        Filter::Problems => "log-filter-problems",
    }
}

/// The last lines of a longer output, for a small panel.
pub fn tail(text: &str) -> String {
    const LINES: usize = 12;
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LINES)..].join("\n")
}
