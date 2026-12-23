//! Which logged actions the log lists.

use hud_domain::action::{ActionRecord, Outcome, Trigger};

/// What the user chose to see.
#[derive(Debug, Default)]
pub struct LogView {
    /// Index into [`visible`].
    pub selected: usize,
    /// Matches target, summary and output.
    pub query: String,
    /// The search field takes the keys.
    pub searching: bool,
    /// Which actions the list shows.
    pub filter: Filter,
    /// The details take most of the height to show more output.
    pub expanded: bool,
}

/// Which actions the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    /// Every action.
    #[default]
    All,
    /// Those hud started by itself.
    Auto,
    /// Those the user started.
    Manual,
    /// Everything that did not succeed, and what is still running.
    Problems,
}

impl Filter {
    /// In the order the user goes through them.
    pub const ALL: [Self; 4] = [Self::All, Self::Auto, Self::Manual, Self::Problems];

    /// The filter after this one.
    #[must_use]
    pub fn next(self) -> Self {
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
#[must_use]
pub fn visible<'a>(actions: &'a [ActionRecord], view: &LogView) -> Vec<&'a ActionRecord> {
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
#[must_use]
pub fn output(record: &ActionRecord) -> Option<&str> {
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
