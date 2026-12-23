//! Package managers as sources of updates.

use futures::future::BoxFuture;
use hud_domain::update::{InstallPermit, SourceId, UpdateCandidate};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Whether a source's command-line tool can be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    /// Installed; the version as the tool reports it.
    Available(String),
    /// Not found in the PATH.
    Missing,
    /// Found but not working.
    Broken(String),
}

/// Result of checking a source.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceCheck {
    /// Available updates; empty when the source cannot tell (see `updates_known`).
    pub candidates: Vec<UpdateCandidate>,
    /// Installed items, for sources that list what they manage (Skills).
    pub installed: Vec<String>,
    /// False when the source cannot know about updates without installing them.
    pub updates_known: bool,
}

/// How an installation ended when the tool ran to completion.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub enum InstallOutcome {
    /// Installed; `output` is the end of what the tool printed, for the log.
    Installed {
        /// Last lines of the tool's output, credentials masked.
        output: String,
    },
    /// The tool asked for a password or other input; nothing was installed.
    NeedsInteraction,
}

/// How much of a download has arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DownloadProgress {
    /// Bytes so far.
    pub fetched: u64,
    /// Bytes in total; `None` while the server has not told.
    pub total: Option<u64>,
}

impl DownloadProgress {
    /// Share of the download that has arrived, 0 to 100; `None` without a total.
    #[must_use]
    pub fn percent(&self) -> Option<u8> {
        let total = self.total.filter(|total| *total > 0)?;
        let percent = u128::from(self.fetched) * 100 / u128::from(total);
        Some(u8::try_from(percent.min(100)).unwrap_or(100))
    }
}

/// Where one package of a joint installation is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallPhase {
    /// Its download runs.
    Downloading(DownloadProgress),
    /// Downloaded; other packages come first.
    Downloaded,
    /// It is being installed.
    Installing,
    /// Its installation ended, while other packages may still be on their way.
    Finished(Result<InstallOutcome, UpdateError>),
}

/// A package of a joint installation reached a phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStep {
    /// Position of its permit in the call.
    pub index: usize,
    /// The phase it is in now.
    pub phase: InstallPhase,
}

/// Why talking to a source failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    /// The tool is not installed.
    #[error("{0} not found")]
    Missing(&'static str),
    /// The tool did not finish in time.
    #[error("{0} timed out")]
    TimedOut(&'static str),
    /// hud is quitting and stopped the tool.
    #[error("{0} was cancelled")]
    Cancelled(&'static str),
    /// The tool failed; the end of its output explains why.
    #[error("{tool} failed: {message}")]
    Failed {
        /// Tool name.
        tool: &'static str,
        /// End of its error output.
        message: String,
    },
    /// The tool's output could not be understood.
    #[error("unexpected output from {tool}: {message}")]
    Unparsable {
        /// Tool name.
        tool: &'static str,
        /// What was wrong.
        message: String,
    },
    /// The permit is for something this source does not install.
    #[error("{0} cannot install this target")]
    WrongTarget(&'static str),
}

/// A package manager that can report and install updates.
///
/// Dyn-compatible (methods return `BoxFuture`) because all sources are held
/// in one list (ADR 0002).
pub trait UpdateSource: Send + Sync {
    /// Which source this is.
    fn id(&self) -> SourceId;

    /// Whether the tool can be used, with its version.
    fn availability(&self) -> BoxFuture<'_, Availability>;

    /// Refreshes the package index if needed and lists available updates.
    fn check(&self) -> BoxFuture<'_, Result<SourceCheck, UpdateError>>;

    /// Installs what the permit allows; consumes it.
    fn install(&self, permit: InstallPermit) -> BoxFuture<'_, Result<InstallOutcome, UpdateError>>;

    /// Whether [`Self::install_together`] is more than one installation after
    /// the other, e.g. because all downloads run first.
    fn installs_together(&self) -> bool {
        false
    }

    /// Installs what the permits allow in one go and reports each package's
    /// phase to `steps`. Returns one result per permit, in the same order.
    ///
    /// Once `stop` fires, no further run of the tool starts; what has not
    /// begun by then is reported as cancelled.
    fn install_together(
        &self,
        permits: Vec<InstallPermit>,
        steps: mpsc::Sender<InstallStep>,
        stop: CancellationToken,
    ) -> BoxFuture<'_, Vec<Result<InstallOutcome, UpdateError>>> {
        Box::pin(async move {
            let mut results = Vec::with_capacity(permits.len());
            for (index, permit) in permits.into_iter().enumerate() {
                if index > 0 && stop.is_cancelled() {
                    results.push(Err(UpdateError::Cancelled("installation")));
                    continue;
                }
                let phase = InstallPhase::Installing;
                let _ = steps.send(InstallStep { index, phase }).await;
                results.push(self.install(permit).await);
            }
            results
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_needs_a_total_and_never_exceeds_100() {
        let percent = |fetched, total| DownloadProgress { fetched, total }.percent();
        assert_eq!(percent(45, Some(180)), Some(25));
        assert_eq!(percent(200, Some(180)), Some(100));
        assert_eq!(percent(45, None), None);
        assert_eq!(percent(0, Some(0)), None);
    }
}
