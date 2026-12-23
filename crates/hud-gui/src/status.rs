//! Status of repositories, jobs and log entries (`docs/DESIGN.md` §3).

use hud_application::usecases::updates::JobState;
use hud_application::usecases::workspaces::RepoState;
use hud_domain::action::Outcome;
use hud_domain::git::{GitOperation, SkipReason};

pub(crate) use hud_display::Status;

use crate::i18n::{Language, Texts as _};

/// What the state of a repository means, in words.
pub(crate) fn repo_text(state: &RepoState, language: Language) -> String {
    let count = |count: &u32| usize::try_from(*count).unwrap_or(usize::MAX);
    match state {
        RepoState::UpToDate => language.t("state-up-to-date"),
        RepoState::Behind(commits) => language.tc("state-behind", count(commits)),
        RepoState::FastForwarded(commits) => language.tc("state-fast-forwarded", count(commits)),
        RepoState::Error(message) => language.ta("state-error", &[("message", message)]),
        RepoState::Skipped(reason) => match reason {
            SkipReason::OperationInProgress(operation) => {
                let operation = language.t(match operation {
                    GitOperation::Merge => "op-merge",
                    GitOperation::Rebase => "op-rebase",
                    GitOperation::CherryPick => "op-cherry-pick",
                    GitOperation::Revert => "op-revert",
                    GitOperation::Bisect => "op-bisect",
                });
                language.ta("skip-operation", &[("operation", &operation)])
            }
            SkipReason::DetachedHead => language.t("skip-detached"),
            SkipReason::NoCommits => language.t("skip-no-commits"),
            SkipReason::NoUpstream => language.t("skip-no-upstream"),
            SkipReason::TrackedChanges => language.t("skip-tracked"),
            SkipReason::Diverged { .. } => language.t("skip-diverged"),
            SkipReason::Ahead(commits) => language.tc("skip-ahead", count(commits)),
            SkipReason::OptedOut => language.t("skip-opted-out"),
        },
    }
}

/// Status and text of an installation.
pub(crate) fn of_job(state: &JobState, language: Language) -> (Status, String) {
    match state {
        JobState::Queued => (Status::Neutral, language.t("job-queued")),
        JobState::Running => (Status::Advisory, language.t("job-running")),
        JobState::Downloading(progress) => {
            let text = language.t("job-downloading");
            let text = match progress.percent() {
                Some(percent) => format!("{text} {percent} %"),
                None => text,
            };
            (Status::Advisory, text)
        }
        JobState::Downloaded => (Status::Advisory, language.t("job-downloaded")),
        JobState::Installing => (Status::Advisory, language.t("job-installing")),
        JobState::Succeeded => (Status::Ok, language.t("job-succeeded")),
        JobState::NeedsInteraction => (Status::Caution, language.t("job-needs-interaction")),
        JobState::Denied(_) => (Status::Warning, language.t("job-denied")),
        JobState::Failed(_) => (Status::Warning, language.t("job-failed")),
        JobState::TimedOut => (Status::Warning, language.t("job-timed-out")),
        JobState::Cancelled => (Status::Caution, language.t("job-cancelled")),
    }
}

/// Status and text of a logged action; `None` while it runs.
pub(crate) fn of_outcome(outcome: Option<&Outcome>, language: Language) -> (Status, String) {
    let text = language.t(match outcome {
        None => "outcome-running",
        Some(Outcome::Succeeded) => "outcome-succeeded",
        Some(Outcome::Failed(_)) => "outcome-failed",
        Some(Outcome::TimedOut) => "outcome-timed-out",
        Some(Outcome::Skipped(_)) => "outcome-skipped",
        Some(Outcome::Cancelled) => "outcome-cancelled",
    });
    (Status::of_outcome(outcome), text)
}
