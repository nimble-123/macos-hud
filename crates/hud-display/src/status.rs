use hud_application::usecases::workspaces::RepoState;
use hud_domain::action::Outcome;
use hud_domain::git::SkipReason;

/// Status levels following the EICAS colour code (`docs/DESIGN.md` §3),
/// mildest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Normal, nothing to do.
    Neutral,
    /// Just done.
    Ok,
    /// Something is available or behind.
    Advisory,
    /// Skipped or needs a manual step.
    Caution,
    /// Failed, blocked or diverged.
    Warning,
}

impl Status {
    /// Statuses that count as a deviation, most severe first.
    pub const DEVIATIONS: [Self; 3] = [Self::Warning, Self::Caution, Self::Advisory];

    /// Status of a repository; `recent` while a fast-forward is highlighted.
    #[must_use]
    pub fn of_repo(state: &RepoState, recent: bool) -> Self {
        match state {
            RepoState::FastForwarded(_) if recent => Self::Ok,
            RepoState::UpToDate | RepoState::FastForwarded(_) => Self::Neutral,
            RepoState::Behind(_) => Self::Advisory,
            RepoState::Skipped(SkipReason::Diverged { .. }) | RepoState::Error(_) => Self::Warning,
            RepoState::Skipped(_) => Self::Caution,
        }
    }

    /// Status of a logged action; `None` while it runs.
    #[must_use]
    pub fn of_outcome(outcome: Option<&Outcome>) -> Self {
        match outcome {
            None => Self::Advisory,
            Some(Outcome::Succeeded) => Self::Ok,
            Some(Outcome::Failed(_) | Outcome::TimedOut) => Self::Warning,
            Some(Outcome::Skipped(_) | Outcome::Cancelled) => Self::Caution,
        }
    }
}
