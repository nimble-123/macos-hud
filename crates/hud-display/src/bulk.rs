//! "Update everything": one confirmation, then a fast-forward for every
//! repository behind and an installation of every package, with one progress
//! until all of them have ended.
//!
//! Each part still passes its own permit in the agents; this only bundles
//! the requests the lists of repositories and updates send one by one.

use std::time::Instant;

use hud_application::usecases::updates::{JobState, JobUpdate};
use hud_application::usecases::workspaces::{RepoReport, RepoState};
use hud_domain::git::RepoPath;
use hud_domain::update::InstallTarget;

/// What was started and what of it is still running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bulk {
    /// Fast-forwards and installations started.
    pub total: usize,
    /// Repositories whose fast-forward has not reported back yet.
    pub repos: Vec<RepoPath>,
    /// Packages whose installation has not ended yet.
    pub targets: Vec<InstallTarget>,
    /// Parts that ended without success.
    pub problems: usize,
    /// When the last part ended.
    pub finished_at: Option<Instant>,
}

impl Bulk {
    /// Starts counting `repos` and `targets`.
    #[must_use]
    pub fn new(repos: Vec<RepoPath>, targets: Vec<InstallTarget>) -> Self {
        Self {
            total: repos.len() + targets.len(),
            repos,
            targets,
            problems: 0,
            finished_at: None,
        }
    }

    /// Parts that have ended, with or without success.
    #[must_use]
    pub fn done(&self) -> usize {
        self.total - self.repos.len() - self.targets.len()
    }

    /// A fast-forward reported back.
    pub fn repo_updated(&mut self, report: &RepoReport, now: Instant) {
        let Some(index) = self.repos.iter().position(|repo| *repo == report.repo) else {
            return;
        };
        self.repos.remove(index);
        let done = matches!(
            report.state,
            RepoState::FastForwarded(_) | RepoState::UpToDate
        );
        self.part_ended(done, now);
    }

    /// An installation changed its state.
    pub fn job_changed(&mut self, job: &JobUpdate, now: Instant) {
        if !job.state.is_finished() {
            return;
        }
        let Some(index) = self.targets.iter().position(|target| *target == job.target) else {
            return;
        };
        self.targets.remove(index);
        self.part_ended(job.state == JobState::Succeeded, now);
    }

    fn part_ended(&mut self, success: bool, now: Instant) {
        self.problems += usize::from(!success);
        if self.done() == self.total {
            self.finished_at = Some(now);
        }
    }
}
