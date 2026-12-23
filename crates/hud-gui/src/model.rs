//! State of the main window.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hud_application::ports::system::{SystemSample, Volume};
use hud_application::settings::{LanguagePreference, OverviewInsight, Settings};
use hud_application::usecases::telemetry::TelemetryStatus;
use hud_application::usecases::updates::{JobId, JobUpdate, SourceReport};
use hud_application::usecases::usage::UsageReport;
use hud_application::usecases::workspaces::{RepoReport, RepoState, WorkspaceReport};
use hud_domain::WorkspacePath;
use hud_domain::action::ActionRecord;
use hud_domain::activity::ActivityCalendar;
use hud_domain::git::{RepoPath, SkipReason};
use hud_domain::update::{InstallTarget, PackageKind, SourceId, Version};
use hud_domain::usage::Period;
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::bulk::Bulk;
use crate::i18n::Language;
use crate::log::LogView;
use crate::repos::ReposView;
use crate::status::{self, Status};
use crate::theme::Appearance;

/// How long a finished fast-forward stays highlighted before it returns to
/// the quiet normal state (`docs/DESIGN.md` §6).
const OK_HIGHLIGHT: Duration = Duration::from_secs(30);
/// How long the footer shows the result of a manual action.
pub(crate) const NOTICE: Duration = Duration::from_secs(5);
/// Load samples kept: every 2 s, so the last two minutes.
pub(crate) const LOAD_SAMPLES: usize = 60;

/// The areas of the window, in sidebar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    #[default]
    Overview,
    Workspaces,
    Updates,
    Ai,
    Log,
    Settings,
}

impl Section {
    pub(crate) const ALL: [Self; 6] = [
        Self::Overview,
        Self::Workspaces,
        Self::Updates,
        Self::Ai,
        Self::Log,
        Self::Settings,
    ];

    /// Message id of the title.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Overview => "section-overview",
            Self::Workspaces => "section-workspaces",
            Self::Updates => "section-updates",
            Self::Ai => "section-ai",
            Self::Log => "section-log",
            Self::Settings => "section-settings",
        }
    }

    /// The section `step` further down, wrapping around.
    pub(crate) fn step(self, step: isize) -> Self {
        let index = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[wrap_step(index, step, Self::ALL.len())]
    }
}

/// What a dialog shows or asks to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Dialog {
    /// Install one update.
    Install(InstallTarget),
    /// Install every update that can be installed now.
    InstallAll(Vec<InstallTarget>),
    /// Fast-forward every repository behind and install every update.
    Everything {
        repos: Vec<RepoPath>,
        targets: Vec<InstallTarget>,
    },
    /// Add hud's entries to Claude Code's settings.
    Telemetry,
    /// Remove a workspace from the config.
    RemoveWorkspace(WorkspacePath),
    /// Quit although installations run.
    Quit,
    /// Every key.
    Help,
}

/// Feedback on the last manual fast-forward, so it never goes unnoticed,
/// even when there was nothing to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FastForwardNotice {
    pub(crate) repo: RepoPath,
    /// `None` while the fast-forward runs.
    pub(crate) result: Option<RepoState>,
    /// When the result arrived; the notice disappears [`NOTICE`] later.
    pub(crate) at: Option<Instant>,
}

/// Progress of a running scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scan {
    pub(crate) done: usize,
    pub(crate) total: usize,
    pub(crate) fetch: bool,
}

/// What does not change while the window is open.
#[derive(Debug, Clone)]
pub(crate) struct Environment {
    /// Shown in the sidebar.
    pub(crate) version: &'static str,
    /// The config file, shown in the settings.
    pub(crate) config: PathBuf,
    /// Written as `~` in paths.
    pub(crate) home: PathBuf,
    /// Zone for showing times.
    pub(crate) time_zone: TimeZone,
    /// Language of macOS, for the preference `auto`.
    pub(crate) system_language: Language,
}

/// Complete state of the main window. Changed only by [`crate::update::update`].
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent conditions, not one state"
)]
pub(crate) struct Model {
    pub(crate) environment: Environment,
    /// Resolved from the preference and macOS.
    pub(crate) language: Language,
    pub(crate) appearance: Appearance,
    /// What macOS shows, for the preference `auto`.
    pub(crate) system_appearance: Appearance,
    pub(crate) preferences: Settings,
    pub(crate) section: Section,
    pub(crate) dialog: Option<Dialog>,
    /// Quits once the running installations have ended.
    pub(crate) quit_when_done: bool,
    /// Everything stops; the window closes as soon as it has.
    pub(crate) quitting: bool,
    /// Time of the last tick; the only clocks `update` knows.
    pub(crate) now: Instant,
    pub(crate) wall: Timestamp,

    pub(crate) workspaces: Vec<WorkspaceReport>,
    pub(crate) syncing: bool,
    pub(crate) scan: Option<Scan>,
    /// When the last sync with fetch ended.
    pub(crate) last_sync: Option<Instant>,
    pub(crate) repos: ReposView,
    pub(crate) fast_forward: Option<FastForwardNotice>,
    /// Repositories fast-forwarded recently, with the time it happened.
    recent_ok: HashMap<RepoPath, Instant>,

    pub(crate) updates: Vec<SourceReport>,
    /// A manual update check runs; cleared by the next update report.
    pub(crate) checking_updates: bool,
    pub(crate) last_check: Option<Instant>,
    /// Installations that are queued or running.
    pub(crate) jobs: BTreeMap<JobId, JobUpdate>,
    /// Installations that ended since the start.
    pub(crate) finished_jobs: BTreeMap<JobId, JobUpdate>,
    /// Version of the app installed while this one runs; it starts with a restart.
    pub(crate) installed: Option<Version>,
    /// Index into [`Model::update_rows`].
    pub(crate) update_selected: usize,
    /// The run started by "update everything", until its result has shown.
    pub(crate) bulk: Option<Bulk>,

    pub(crate) usage: Option<Box<UsageReport>>,
    pub(crate) period: Period,
    pub(crate) telemetry: Option<Box<TelemetryStatus>>,
    /// Telemetry was switched on here; running sessions need a restart.
    pub(crate) telemetry_requested: bool,

    /// Most recent logged actions, newest first.
    pub(crate) actions: Vec<ActionRecord>,
    pub(crate) log: LogView,

    /// Keyboard cursor in the settings, once it was moved.
    pub(crate) settings_cursor: Option<usize>,
    /// Why the last change was not saved.
    pub(crate) settings_rejected: Option<String>,

    pub(crate) git_activity: Option<ActivityCalendar>,
    /// Recent load, oldest first.
    pub(crate) load: VecDeque<SystemSample>,
    pub(crate) volumes: Vec<Volume>,
}

/// The version `target` installs when it is the Homebrew formula of this app.
pub(crate) fn app_update(target: &InstallTarget) -> Option<&Version> {
    let InstallTarget::Package(candidate) = target else {
        return None;
    };
    let name = candidate.name.as_str();
    let is_app = candidate.source == SourceId::Homebrew
        && candidate.kind == PackageKind::Formula
        && (name == "hud-app" || name.ends_with("/hud-app"));
    is_app.then_some(&candidate.latest)
}

impl Model {
    pub(crate) fn new(
        environment: Environment,
        preferences: Settings,
        system_appearance: Appearance,
        now: Instant,
        wall: Timestamp,
    ) -> Self {
        let mut model = Self {
            language: environment.system_language,
            environment,
            appearance: system_appearance,
            system_appearance,
            preferences: Settings::default(),
            section: Section::default(),
            dialog: None,
            quit_when_done: false,
            quitting: false,
            now,
            wall,
            workspaces: Vec::new(),
            syncing: false,
            scan: None,
            last_sync: None,
            repos: ReposView::default(),
            fast_forward: None,
            recent_ok: HashMap::new(),
            updates: Vec::new(),
            checking_updates: false,
            last_check: None,
            jobs: BTreeMap::new(),
            finished_jobs: BTreeMap::new(),
            update_selected: 0,
            bulk: None,
            usage: None,
            period: Period::default(),
            telemetry: None,
            installed: None,
            telemetry_requested: false,
            actions: Vec::new(),
            log: LogView::default(),
            settings_cursor: None,
            settings_rejected: None,
            git_activity: None,
            load: VecDeque::new(),
            volumes: Vec::new(),
        };
        model.apply_preferences(preferences);
        model
    }

    /// Takes over new settings; language and appearance change at once.
    pub(crate) fn apply_preferences(&mut self, preferences: Settings) {
        self.language = match preferences.language {
            LanguagePreference::Auto => self.environment.system_language,
            LanguagePreference::De => Language::De,
            LanguagePreference::En => Language::En,
        };
        self.appearance = Appearance::resolve(preferences.theme, self.system_appearance);
        self.preferences = preferences;
    }

    /// Whether the overview shows `insight`.
    pub(crate) fn shows(&self, insight: OverviewInsight) -> bool {
        self.preferences.overview.shows(insight)
    }

    /// `path` with the home directory written as `~`.
    pub(crate) fn tilde(&self, path: &Path) -> String {
        crate::format::tilde(path, &self.environment.home)
    }

    /// All repositories in display order, across workspaces.
    pub(crate) fn repo_reports(&self) -> impl Iterator<Item = &RepoReport> {
        self.workspaces
            .iter()
            .filter_map(|workspace| workspace.repos.as_ref())
            .flatten()
    }

    /// A repository's path relative to its workspace, as the list shows it.
    pub(crate) fn repo_label(&self, repo: &RepoPath) -> String {
        self.workspaces
            .iter()
            .find_map(|w| repo.as_path().strip_prefix(w.workspace.as_path()).ok())
            .filter(|relative| !relative.as_os_str().is_empty())
            .map_or_else(
                || self.tilde(repo.as_path()),
                |relative| relative.display().to_string(),
            )
    }

    pub(crate) fn repo_status(&self, report: &RepoReport) -> Status {
        status::of_repo(&report.state, self.recent_ok.contains_key(&report.repo))
    }

    /// A manual fast-forward of `repo` has not reported back yet.
    pub(crate) fn is_fast_forwarding(&self, repo: &RepoPath) -> bool {
        let single = self
            .fast_forward
            .as_ref()
            .is_some_and(|notice| notice.repo == *repo && notice.result.is_none());
        single
            || self
                .bulk
                .as_ref()
                .is_some_and(|bulk| bulk.repos.contains(repo))
    }

    pub(crate) fn mark_fast_forwards<'r>(
        &mut self,
        reports: impl IntoIterator<Item = &'r RepoReport>,
    ) {
        for report in reports {
            if matches!(report.state, RepoState::FastForwarded(_)) {
                self.recent_ok.insert(report.repo.clone(), self.now);
            }
        }
    }

    /// Ends highlights and notices that were shown long enough.
    pub(crate) fn expire(&mut self) {
        let now = self.now;
        let shown = |at: Instant, limit| now.duration_since(at) < limit;
        self.recent_ok.retain(|_, at| shown(*at, OK_HIGHLIGHT));
        self.fast_forward = self
            .fast_forward
            .take()
            .filter(|notice| notice.at.is_none_or(|at| shown(at, NOTICE)));
        self.bulk = self
            .bulk
            .take()
            .filter(|bulk| bulk.finished_at.is_none_or(|at| shown(at, NOTICE)));
    }

    /// Everything the Updates section lists that can be selected.
    pub(crate) fn update_rows(&self) -> Vec<InstallTarget> {
        let mut rows = Vec::new();
        for report in &self.updates {
            let Some(Ok(check)) = &report.check else {
                continue;
            };
            if check.updates_known {
                rows.extend(check.candidates.iter().cloned().map(InstallTarget::Package));
            } else if report.source == SourceId::Skills {
                rows.push(InstallTarget::AllSkills);
            }
        }
        rows
    }

    /// Not pinned and not already queued or running.
    pub(crate) fn can_install(&self, target: &InstallTarget) -> bool {
        let pinned = match target {
            InstallTarget::Package(candidate) => candidate.pinned,
            InstallTarget::AllSkills => false,
        };
        !pinned && !self.is_installing(target)
    }

    pub(crate) fn is_installing(&self, target: &InstallTarget) -> bool {
        self.jobs.values().any(|job| job.target == *target)
    }

    pub(crate) fn installable(&self) -> Vec<InstallTarget> {
        let mut rows = self.update_rows();
        rows.retain(|target| self.can_install(target));
        rows
    }

    /// The job that last touched `target`: a running one first, else the
    /// latest finished one.
    pub(crate) fn job_for(&self, target: &InstallTarget) -> Option<&JobUpdate> {
        let matches = |job: &&JobUpdate| job.target == *target;
        self.jobs
            .values()
            .find(matches)
            .or_else(|| self.finished_jobs.values().rev().find(matches))
    }

    /// Whether a manual fast-forward would do something here.
    pub(crate) fn can_fast_forward(&self, report: &RepoReport) -> bool {
        matches!(
            report.state,
            RepoState::Behind(_) | RepoState::Skipped(SkipReason::OptedOut)
        ) && !self.is_fast_forwarding(&report.repo)
    }

    /// Seconds from `earlier` to the last tick.
    pub(crate) fn seconds_since(&self, earlier: Instant) -> u64 {
        self.now.saturating_duration_since(earlier).as_secs()
    }
}

/// Moves an index up (`-1`) or down (`1`), wrapping around at both ends. An
/// empty list keeps it at 0.
pub(crate) fn wrap_step(index: usize, step: isize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (index.cast_signed() + step)
        .rem_euclid(count.cast_signed())
        .cast_unsigned()
}
