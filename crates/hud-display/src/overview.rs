//! What the overview reports: only what deviates.

use std::path::Path;

use hud_application::ports::system::Volume;
use hud_application::settings::Billing;
use hud_application::usecases::updates::SourceReport;
use hud_application::usecases::usage::UsageReport;
use hud_application::usecases::workspaces::{RepoState, WorkspaceReport};
use hud_domain::action::{ActionRecord, Outcome};
use hud_domain::git::SkipReason;
use hud_domain::update::{SourceId, UpdateCandidate};
use hud_domain::usage::{CostEstimate, PRICES_AS_OF, Period, PlanWindow, Provider};
use jiff::{SignedDuration, Timestamp};

use crate::Status;

/// How far back problems from the log count.
const PROBLEM_WINDOW: SignedDuration = SignedDuration::from_hours(24);
/// Below this share of free space, in percent, a volume is reported.
const LOW_SPACE: u8 = 10;
/// From this share of a subscription window on, in per mille, it is reported.
const PLAN_ATTENTION: u16 = 800;
/// From this share on it is a caution.
const PLAN_CAUTION: u16 = 900;

/// Why the overview mentions a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoIssue {
    /// The state could not be read or a fast-forward failed.
    Error,
    /// Local and remote commits.
    Diverged,
    /// Not touched for another reason.
    Skipped,
    /// Local commits only.
    Unpushed,
    /// A fast-forward is possible.
    Behind,
}

impl RepoIssue {
    /// What to report about `state`; without `unpushed`, repositories with
    /// local commits count as skipped.
    #[must_use]
    pub fn of(state: &RepoState, unpushed: bool) -> Option<Self> {
        match state {
            RepoState::UpToDate | RepoState::FastForwarded(_) => None,
            // Opted out means behind and waiting for a manual fast-forward.
            RepoState::Behind(_) | RepoState::Skipped(SkipReason::OptedOut) => Some(Self::Behind),
            RepoState::Skipped(SkipReason::Diverged { .. }) => Some(Self::Diverged),
            RepoState::Skipped(SkipReason::Ahead(_)) if unpushed => Some(Self::Unpushed),
            RepoState::Skipped(_) => Some(Self::Skipped),
            RepoState::Error(_) => Some(Self::Error),
        }
    }

    /// How severe it is.
    #[must_use]
    pub fn status(self) -> Status {
        match self {
            Self::Error | Self::Diverged => Status::Warning,
            Self::Skipped | Self::Unpushed => Status::Caution,
            Self::Behind => Status::Advisory,
        }
    }
}

/// Logged actions that ended without success in the last 24 hours, as the
/// log's problems filter shows them, but without those still running.
pub fn recent_problems(
    actions: &[ActionRecord],
    now: Timestamp,
) -> impl Iterator<Item = &ActionRecord> {
    let since = now - PROBLEM_WINDOW;
    actions.iter().filter(move |record| {
        let failed = record
            .outcome
            .as_ref()
            .is_some_and(|outcome| *outcome != Outcome::Succeeded);
        failed && record.finished_at.unwrap_or(record.started_at) >= since
    })
}

/// Volumes that hold the system or a workspace and run out of space.
#[must_use]
pub fn low_volumes<'a>(volumes: &'a [Volume], workspaces: &[WorkspaceReport]) -> Vec<&'a Volume> {
    let paths = std::iter::once(Path::new("/"))
        .chain(workspaces.iter().map(|report| report.workspace.as_path()));
    let mut seen: Vec<&Volume> = Vec::new();
    for path in paths {
        if let Some(volume) = Volume::holding(volumes, path)
            && seen.iter().all(|other| other.mount != volume.mount)
        {
            seen.push(volume);
        }
    }
    seen.retain(|volume| {
        u128::from(volume.available) * 100 < u128::from(volume.total) * u128::from(LOW_SPACE)
    });
    seen
}

/// Updates that can be installed, with their source; pinned packages do not count.
pub fn unpinned(updates: &[SourceReport]) -> impl Iterator<Item = (SourceId, &UpdateCandidate)> {
    updates
        .iter()
        .filter_map(|report| Some((report.source, report.check.as_ref()?.as_ref().ok()?)))
        .flat_map(|(source, check)| {
            check
                .candidates
                .iter()
                .map(move |candidate| (source, candidate))
        })
        .filter(|(_, candidate)| !candidate.pinned)
}

/// Which of the two windows of a subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowRole {
    /// The short one.
    Primary,
    /// The long one.
    Secondary,
}

/// Status of a subscription window from its used share, in per mille;
/// `None` while there is plenty left.
#[must_use]
pub fn plan_status(used_permille: u16) -> Option<Status> {
    match used_permille {
        0..PLAN_ATTENTION => None,
        PLAN_ATTENTION..PLAN_CAUTION => Some(Status::Advisory),
        PLAN_CAUTION.. => Some(Status::Caution),
    }
}

/// A subscription window that is almost used up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanLimit {
    /// Whose subscription.
    pub provider: Provider,
    /// Which of its windows.
    pub role: WindowRole,
    /// The window.
    pub window: PlanWindow,
    /// Used share in per mille, at most 1000.
    pub used_permille: u16,
    /// How severe it is.
    pub status: Status,
}

/// Subscription windows that still run and are almost used up.
#[must_use]
pub fn plan_limits(usage: &UsageReport, now: Timestamp) -> Vec<PlanLimit> {
    let mut limits = Vec::new();
    for source in &usage.sources {
        let Some(plan) = &source.plan else { continue };
        for (window, role) in [
            (plan.primary, WindowRole::Primary),
            (plan.secondary, WindowRole::Secondary),
        ] {
            let Some(window) = window.filter(|window| window.is_current(now)) else {
                continue;
            };
            let used_permille = window.used_permille.min(1000);
            if let Some(status) = plan_status(used_permille) {
                limits.push(PlanLimit {
                    provider: source.state.provider,
                    role,
                    window,
                    used_permille,
                    status,
                });
            }
        }
    }
    limits
}

/// Tokens and cost of today, all sources together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiToday {
    /// Tokens of all kinds.
    pub tokens: u64,
    /// Estimated cost.
    pub cost: CostEstimate,
    /// Sources with usage today.
    pub sources: Vec<Provider>,
    /// Only a pure API setup pays what the estimate says.
    pub billing: Billing,
}

/// Usage of today; `None` before any source has reported it.
#[must_use]
pub fn ai_today(usage: &UsageReport, billing: impl Fn(Provider) -> Billing) -> Option<AiToday> {
    let today: Vec<_> = usage
        .sources
        .iter()
        .filter_map(|source| Some((source.state.provider, source.period(Period::Today)?)))
        .collect();
    if today.is_empty() {
        return None;
    }
    let api = usage
        .sources
        .iter()
        .all(|source| billing(source.state.provider) == Billing::Api);
    Some(AiToday {
        tokens: today
            .iter()
            .map(|(_, usage)| usage.tokens.value.total())
            .sum(),
        cost: CostEstimate {
            micro_usd: today
                .iter()
                .map(|(_, usage)| usage.cost.value.micro_usd)
                .sum(),
            prices_as_of: PRICES_AS_OF,
        },
        sources: today.iter().map(|(provider, _)| *provider).collect(),
        billing: if api {
            Billing::Api
        } else {
            Billing::Subscription
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_status_starts_at_eighty_and_cautions_from_ninety_percent() {
        assert_eq!(plan_status(799), None);
        assert_eq!(plan_status(800), Some(Status::Advisory));
        assert_eq!(plan_status(900), Some(Status::Caution));
        assert_eq!(plan_status(1000), Some(Status::Caution));
    }

    #[test]
    fn unpushed_commits_count_as_skipped_when_not_wanted() {
        let ahead = RepoState::Skipped(SkipReason::Ahead(2));
        assert_eq!(RepoIssue::of(&ahead, true), Some(RepoIssue::Unpushed));
        assert_eq!(RepoIssue::of(&ahead, false), Some(RepoIssue::Skipped));
    }

    #[test]
    fn an_opted_out_repository_counts_as_behind() {
        let opted_out = RepoState::Skipped(SkipReason::OptedOut);
        assert_eq!(RepoIssue::of(&opted_out, true), Some(RepoIssue::Behind));
    }
}
