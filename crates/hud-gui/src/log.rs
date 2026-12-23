//! Which logged actions the Log section lists.

use hud_domain::action::{ActionRecord, Outcome, Trigger};

/// What the Log section shows.
#[derive(Debug, Default)]
pub(crate) struct LogView {
    /// Index into [`visible`].
    pub(crate) selected: usize,
    /// Matches target, summary and output.
    pub(crate) query: String,
    /// The search field takes the keys.
    pub(crate) searching: bool,
    pub(crate) filter: Filter,
    /// The details take most of the height to show more output.
    pub(crate) expanded: bool,
}

/// Which actions the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Filter {
    #[default]
    All,
    Auto,
    Manual,
    /// Everything that did not succeed, and what is still running.
    Problems,
}

impl Filter {
    pub(crate) const ALL: [Self; 4] = [Self::All, Self::Auto, Self::Manual, Self::Problems];

    /// Message id of the name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::All => "log-filter-all",
            Self::Auto => "log-filter-auto",
            Self::Manual => "log-filter-manual",
            Self::Problems => "log-filter-problems",
        }
    }

    pub(crate) fn next(self) -> Self {
        let index = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    fn admits(self, record: &ActionRecord) -> bool {
        match self {
            Self::All => true,
            Self::Auto => record.trigger == Trigger::Auto,
            Self::Manual => record.trigger == Trigger::Manual,
            Self::Problems => record.outcome != Some(Outcome::Succeeded),
        }
    }
}

/// Actions that pass filter and search, in the order of `actions`.
pub(crate) fn visible<'a>(actions: &'a [ActionRecord], view: &LogView) -> Vec<&'a ActionRecord> {
    let query = view.query.to_lowercase();
    actions
        .iter()
        .filter(|record| view.filter.admits(record))
        .filter(|record| query.is_empty() || haystack(record).contains(&query))
        .collect()
}

fn haystack(record: &ActionRecord) -> String {
    format!(
        "{} {} {}",
        record.target,
        record.summary.as_deref().unwrap_or_default(),
        output(record).unwrap_or_default()
    )
    .to_lowercase()
}

/// What the tool printed when the action did not succeed.
pub(crate) fn output(record: &ActionRecord) -> Option<&str> {
    match &record.outcome {
        Some(Outcome::Failed(text) | Outcome::Skipped(text)) if !text.trim().is_empty() => {
            Some(text)
        }
        Some(
            Outcome::Failed(_)
            | Outcome::Skipped(_)
            | Outcome::Succeeded
            | Outcome::Cancelled
            | Outcome::TimedOut,
        )
        | None => None,
    }
}

/// The last lines of a longer output, for a small panel.
pub(crate) fn tail(text: &str) -> String {
    const LINES: usize = 12;
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LINES)..].join("\n")
}
