//! State transitions of the main window.

use std::path::PathBuf;
use std::time::Instant;

use hud_application::ports::telemetry::{ClaudeTelemetry, ReceiverState};
use hud_application::settings::SettingsChange;
use hud_application::usecases::updates::{JobState, JobUpdate};
use hud_application::usecases::workspaces::{RepoReport, WorkspaceReport};
use hud_application::{
    AppEvent, Command, LogCommand, ReportSource, SettingsCommand, TelemetryCommand, UpdateCommand,
    WorkspaceCommand,
};
use hud_display::wrap_step;
use hud_domain::WorkspacePath;
use hud_domain::git::RepoPath;
use hud_domain::update::InstallTarget;
use hud_domain::usage::Period;
use jiff::Timestamp;

use crate::log::{self, Filter};
use crate::model::{Dialog, FastForwardNotice, LOAD_SAMPLES, Model, Scan, Section, app_update};
use crate::repos::{self, Leave, Selection};
use crate::settings_rows::{self, SettingsRow};
use crate::theme::Appearance;
use hud_display::bulk::Bulk;

/// What happened: an event from the agents, the clock, or the user.
#[derive(Debug, Clone)]
pub(crate) enum Msg {
    App(Box<AppEvent>),
    Tick(Instant, Timestamp),
    /// macOS switched between light and dark.
    SystemAppearance(Appearance),

    Open(Section),
    /// Opens the section further down or up.
    StepSection(isize),
    /// Looks again at what the open section shows.
    Refresh,
    /// Moves the selection, or scrolls where there is none.
    Step(isize),
    /// Enter: what the selected row or the open dialog offers.
    Accept,
    /// Esc: closes the dialog or drops the search.
    Cancel,
    ShowHelp,
    /// Quits, after asking when installations run.
    Quit,
    /// Quits even if installations are cancelled by it.
    QuitNow,

    StartSearch,
    Type(String),
    /// Deletes the last character of the search.
    Erase,

    Select(Selection),
    /// Opens or closes a workspace or a group.
    Fold(PathBuf, bool),
    /// `←`: closes the group, or selects the row it belongs to.
    Leave,
    /// `→`: opens the selected group.
    Enter,
    ShowAllRepos(bool),
    SortByStatus(bool),
    FastForward(RepoPath),
    FastForwardSelected,

    SelectUpdate(usize),
    AskInstall(InstallTarget),
    AskInstallSelected,
    AskInstallAll,
    AskEverything,

    ShowPeriod(Period),
    StepPeriod(isize),
    AskTelemetry,

    FilterLog(Filter),
    SelectAction(usize),
    ExpandDetails(bool),

    Change(SettingsChange),
    /// Moves the selected choice or flips the switch.
    StepSetting(isize),
    AddWorkspace,
    /// A folder from the system dialog.
    WorkspacePicked(String),
    AskRemoveWorkspace(WorkspacePath),
    /// Asks to remove the workspace under the keyboard cursor.
    AskRemoveSelected,
}

/// What the window has to do after a transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Hand this to the agents.
    Run(Command),
    /// Bring the selected row into view.
    Reveal,
    /// Scroll the section by this many lines.
    Scroll(isize),
    /// Ask macOS for a folder.
    PickFolder,
    /// Stop the agents, then close.
    Quit,
}

/// Applies a message to the model and returns what follows from it.
///
/// Pure: no I/O and no clock, so every transition is unit-testable.
pub(crate) fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
    match msg {
        Msg::App(event) => return on_event(model, *event),
        Msg::Tick(now, wall) => {
            model.now = now;
            model.wall = wall;
            model.expire();
        }
        Msg::SystemAppearance(appearance) => {
            model.system_appearance = appearance;
            model.appearance = Appearance::resolve(model.preferences.theme, appearance);
        }
        Msg::Open(section) => return open(model, section),
        Msg::StepSection(step) => {
            let section = model.section.step(step);
            return open(model, section);
        }
        Msg::Refresh => return refresh(model),
        Msg::Step(step) => return step_selection(model, step),
        Msg::Accept => return accept(model),
        Msg::Cancel => cancel(model),
        Msg::ShowHelp => model.dialog = Some(Dialog::Help),
        Msg::Quit => return quit(model),
        Msg::QuitNow => return quit_now(model),
        Msg::StartSearch => match model.section {
            Section::Workspaces => model.repos.searching = true,
            Section::Log => model.log.searching = true,
            Section::Overview | Section::Updates | Section::Ai | Section::Settings => {}
        },
        Msg::Type(text) => edit_query(model, |query| query.push_str(&text)),
        Msg::Erase => edit_query(model, |query| {
            query.pop();
        }),
        Msg::Select(selection) => model.repos.selected = Some(selection),
        Msg::Fold(path, open) => {
            model.repos.open.insert(path, open);
        }
        Msg::Leave => match repos::leave(model) {
            Some(Leave::Close(path)) => {
                model.repos.open.insert(path, false);
            }
            Some(Leave::Select(selection)) => {
                model.repos.selected = Some(selection);
                return vec![Effect::Reveal];
            }
            None => {}
        },
        Msg::Enter => fold_selected(model, |_| true),
        Msg::ShowAllRepos(all) => model.repos.all = all,
        Msg::SortByStatus(by_status) => model.repos.by_status = by_status,
        Msg::FastForward(repo) => return fast_forward(model, repo),
        Msg::FastForwardSelected => return fast_forward_selected(model),
        Msg::SelectUpdate(index) => model.update_selected = index,
        Msg::AskInstall(target) => ask_install(model, target),
        Msg::AskInstallSelected => {
            if let Some(target) = model.update_rows().get(model.update_selected) {
                ask_install(model, target.clone());
            }
        }
        Msg::AskInstallAll => {
            let targets = model.installable();
            if !targets.is_empty() {
                model.dialog = Some(Dialog::InstallAll(targets));
            }
        }
        Msg::AskEverything => ask_everything(model),
        Msg::ShowPeriod(period) => model.period = period,
        Msg::StepPeriod(step) => {
            let index = Period::ALL.iter().position(|p| *p == model.period);
            let next = wrap_step(index.unwrap_or(0), step, Period::ALL.len());
            model.period = Period::ALL[next];
        }
        Msg::AskTelemetry => {
            if can_enable_telemetry(model) {
                model.dialog = Some(Dialog::Telemetry);
            }
        }
        Msg::FilterLog(filter) => {
            model.log.filter = filter;
            model.log.selected = 0;
        }
        Msg::SelectAction(index) => model.log.selected = index,
        Msg::ExpandDetails(expanded) => model.log.expanded = expanded,
        Msg::Change(change) => return vec![run_change(change)],
        Msg::StepSetting(step) => return step_setting(model, step),
        Msg::AddWorkspace => return vec![Effect::PickFolder],
        Msg::WorkspacePicked(path) => {
            return vec![run_change(SettingsChange::AddWorkspace(path))];
        }
        Msg::AskRemoveWorkspace(path) => model.dialog = Some(Dialog::RemoveWorkspace(path)),
        Msg::AskRemoveSelected => {
            if let Some(SettingsRow::Workspace(path)) = settings_row(model) {
                model.dialog = Some(Dialog::RemoveWorkspace(path));
            }
        }
    }
    Vec::new()
}

fn run_change(change: SettingsChange) -> Effect {
    Effect::Run(Command::Settings(SettingsCommand::Change(change)))
}

const LOAD_LOG: Effect = Effect::Run(Command::Log(LogCommand::Load));

fn open(model: &mut Model, section: Section) -> Vec<Effect> {
    model.section = section;
    model.repos.searching = false;
    model.log.searching = false;
    model.settings_cursor = None;
    match section {
        // The log changes in the background; read it whenever it is shown.
        Section::Log => vec![LOAD_LOG],
        Section::Overview
        | Section::Workspaces
        | Section::Updates
        | Section::Ai
        | Section::Settings => Vec::new(),
    }
}

fn refresh(model: &mut Model) -> Vec<Effect> {
    let sync = Effect::Run(Command::Workspaces(WorkspaceCommand::SyncNow));
    let check = Effect::Run(Command::Updates(UpdateCommand::CheckNow));
    let mut effects = Vec::new();
    let (repos, updates) = match model.section {
        Section::Overview => (true, true),
        Section::Workspaces => (true, false),
        Section::Updates => (false, true),
        Section::Ai => (false, false),
        Section::Log => return vec![LOAD_LOG],
        Section::Settings => {
            model.settings_rejected = None;
            return vec![Effect::Run(Command::Settings(SettingsCommand::Reload))];
        }
    };
    if repos && !model.syncing {
        effects.push(sync);
    }
    if updates && !model.checking_updates {
        model.checking_updates = true;
        effects.push(check);
    }
    effects
}

fn step_selection(model: &mut Model, step: isize) -> Vec<Effect> {
    match model.section {
        Section::Overview | Section::Ai => return vec![Effect::Scroll(step)],
        Section::Workspaces => {
            model.repos.selected = repos::stepped(model, step);
        }
        Section::Updates => {
            let count = model.update_rows().len();
            model.update_selected = wrap_step(model.update_selected, step, count);
        }
        Section::Log => {
            let count = log::visible(&model.actions, &model.log).len();
            model.log.selected = wrap_step(model.log.selected, step, count);
        }
        Section::Settings => {
            let count = settings_rows::rows(&model.preferences).len();
            model.settings_cursor = Some(match model.settings_cursor {
                Some(cursor) => wrap_step(cursor, step, count),
                None if step < 0 => count.saturating_sub(1),
                None => 0,
            });
        }
    }
    vec![Effect::Reveal]
}

fn accept(model: &mut Model) -> Vec<Effect> {
    if let Some(dialog) = model.dialog.take() {
        return confirm(model, dialog);
    }
    match model.section {
        Section::Workspaces if model.repos.searching => model.repos.searching = false,
        Section::Log if model.log.searching => model.log.searching = false,
        Section::Workspaces => {
            let rows = repos::rows(model);
            let on_repo = repos::selected_index(model, &rows)
                .and_then(|index| rows[index].repo())
                .is_some();
            if on_repo {
                return fast_forward_selected(model);
            }
            fold_selected(model, |open| !open);
        }
        Section::Updates => return update(model, Msg::AskInstallSelected),
        Section::Log => model.log.expanded = !model.log.expanded,
        Section::Settings => return step_setting(model, 1),
        Section::Overview | Section::Ai => {}
    }
    Vec::new()
}

/// Runs what the dialog asked for. Each installation passes the permit
/// rules on its own.
fn confirm(model: &mut Model, dialog: Dialog) -> Vec<Effect> {
    match dialog {
        Dialog::Install(target) => vec![install(target)],
        Dialog::InstallAll(targets) => vec![install_all(targets)],
        Dialog::Everything { repos, targets } => {
            model.bulk = Some(Bulk::new(repos.clone(), targets.clone()));
            repos
                .into_iter()
                .map(|repo| Effect::Run(Command::Workspaces(WorkspaceCommand::FastForward(repo))))
                .chain((!targets.is_empty()).then(|| install_all(targets)))
                .collect()
        }
        Dialog::Telemetry => {
            model.telemetry_requested = true;
            vec![Effect::Run(Command::Telemetry(TelemetryCommand::Enable))]
        }
        Dialog::RemoveWorkspace(path) => vec![run_change(SettingsChange::RemoveWorkspace(path))],
        // Waiting is the default: it leaves no package half installed.
        Dialog::Quit if model.jobs.is_empty() => quit_now(model),
        Dialog::Quit => {
            model.quit_when_done = true;
            vec![Effect::Run(Command::Updates(UpdateCommand::Drain))]
        }
        Dialog::Help => Vec::new(),
    }
}

fn install(target: InstallTarget) -> Effect {
    Effect::Run(Command::Updates(UpdateCommand::Install {
        target,
        confirmed: true,
    }))
}

/// In one request, so a source can install its packages together.
fn install_all(targets: Vec<InstallTarget>) -> Effect {
    Effect::Run(Command::Updates(UpdateCommand::InstallAll {
        targets,
        confirmed: true,
    }))
}

fn cancel(model: &mut Model) {
    if model.dialog.take().is_some() {
        return;
    }
    match model.section {
        Section::Workspaces => {
            model.repos.query.clear();
            model.repos.searching = false;
        }
        Section::Log => {
            model.log.query.clear();
            model.log.searching = false;
            model.log.selected = 0;
        }
        Section::Settings => model.settings_cursor = None,
        Section::Overview | Section::Updates | Section::Ai => {}
    }
}

/// Quits at once unless installations run; then the dialog asks first. A
/// second request while asking or waiting quits for good.
fn quit(model: &mut Model) -> Vec<Effect> {
    let asked = model.quit_when_done || model.dialog == Some(Dialog::Quit);
    if model.jobs.is_empty() || asked {
        return quit_now(model);
    }
    model.dialog = Some(Dialog::Quit);
    Vec::new()
}

fn quit_now(model: &mut Model) -> Vec<Effect> {
    model.dialog = None;
    if std::mem::replace(&mut model.quitting, true) {
        return Vec::new();
    }
    vec![Effect::Quit]
}

fn edit_query(model: &mut Model, edit: impl FnOnce(&mut String)) {
    match model.section {
        Section::Workspaces => edit(&mut model.repos.query),
        Section::Log => {
            edit(&mut model.log.query);
            model.log.selected = 0;
        }
        Section::Overview | Section::Updates | Section::Ai | Section::Settings => {}
    }
}

/// Opens or closes the selected workspace or group; `open` gets its state.
fn fold_selected(model: &mut Model, open: impl FnOnce(bool) -> bool) {
    let rows = repos::rows(model);
    let fold = repos::selected_index(model, &rows)
        .and_then(|index| rows[index].fold())
        .map(|(path, now)| (path.to_path_buf(), open(now)));
    if let Some((path, open)) = fold {
        model.repos.open.insert(path, open);
    }
}

fn fast_forward(model: &mut Model, repo: RepoPath) -> Vec<Effect> {
    model.fast_forward = Some(FastForwardNotice {
        repo: repo.clone(),
        result: None,
        at: None,
    });
    vec![Effect::Run(Command::Workspaces(
        WorkspaceCommand::FastForward(repo),
    ))]
}

fn fast_forward_selected(model: &mut Model) -> Vec<Effect> {
    let rows = repos::rows(model);
    let repo = repos::selected_index(model, &rows)
        .and_then(|index| rows[index].repo())
        .map(|report| report.repo.clone());
    repo.map_or_default(|repo| fast_forward(model, repo))
}

fn ask_install(model: &mut Model, target: InstallTarget) {
    if model.can_install(&target) {
        if let Some(index) = model.update_rows().iter().position(|row| *row == target) {
            model.update_selected = index;
        }
        model.dialog = Some(Dialog::Install(target));
    }
}

/// Repositories behind their upstream, also where automatic fast-forward is
/// off, and every package; nothing to do or a run still going asks nothing.
pub(crate) fn everything(model: &Model) -> Option<(Vec<RepoPath>, Vec<InstallTarget>)> {
    if model
        .bulk
        .as_ref()
        .is_some_and(|bulk| bulk.finished_at.is_none())
    {
        return None;
    }
    let repos: Vec<RepoPath> = model
        .repo_reports()
        .filter(|report| model.can_fast_forward(report))
        .map(|report| report.repo.clone())
        .collect();
    let targets = model.installable();
    (!repos.is_empty() || !targets.is_empty()).then_some((repos, targets))
}

fn ask_everything(model: &mut Model) {
    if let Some((repos, targets)) = everything(model) {
        model.dialog = Some(Dialog::Everything { repos, targets });
    }
}

/// Only when hud listens, Claude Code is not set up yet and nothing conflicts.
pub(crate) fn can_enable_telemetry(model: &Model) -> bool {
    model.telemetry.as_ref().is_some_and(|status| {
        status.claude == ClaudeTelemetry::Disabled
            && matches!(status.receiver, ReceiverState::Listening(_))
    })
}

fn settings_row(model: &Model) -> Option<SettingsRow> {
    settings_rows::rows(&model.preferences)
        .get(model.settings_cursor?)
        .cloned()
}

fn step_setting(model: &Model, step: isize) -> Vec<Effect> {
    match settings_row(model) {
        Some(SettingsRow::AddWorkspace) => vec![Effect::PickFolder],
        Some(row) => settings_rows::change(&model.preferences, &row, step)
            .map(run_change)
            .into_iter()
            .collect(),
        None => Vec::new(),
    }
}

fn on_event(model: &mut Model, event: AppEvent) -> Vec<Effect> {
    let mut effects = Vec::new();
    // The overview reports problems from the log, so it follows it too.
    if adds_log_entries(&event) {
        effects.push(LOAD_LOG);
    }
    match event {
        AppEvent::Workspaces { reports, source } => on_workspaces(model, reports, source),
        AppEvent::SyncStarted => model.syncing = true,
        AppEvent::ScanStarted { total, fetch } => {
            model.scan = Some(Scan {
                done: 0,
                total,
                fetch,
            });
        }
        AppEvent::RepoScanned { workspace, report } => on_scanned(model, &workspace, report),
        AppEvent::RepoUpdated(report) => on_repo(model, report),
        AppEvent::Updates(reports) => {
            model.updates = reports;
            model.checking_updates = false;
            model.last_check = Some(model.now);
            clamp_updates(model);
        }
        AppEvent::SourceUpdated(report) => {
            match model.updates.iter_mut().find(|r| r.source == report.source) {
                Some(existing) => *existing = report,
                None => model.updates.push(report),
            }
            clamp_updates(model);
        }
        AppEvent::Job(job) => on_job(model, job),
        AppEvent::JobsFinished => {
            if model.quit_when_done {
                effects.extend(quit_now(model));
            }
        }
        AppEvent::Settings(preferences) => {
            model.apply_preferences(*preferences);
            model.settings_rejected = None;
            let count = settings_rows::rows(&model.preferences).len();
            model.settings_cursor = model.settings_cursor.map(|c| c.min(count - 1));
        }
        AppEvent::SettingsRejected(reason) => model.settings_rejected = Some(reason),
        AppEvent::Actions(actions) => {
            model.actions = actions;
            let count = log::visible(&model.actions, &model.log).len();
            model.log.selected = model.log.selected.min(count.saturating_sub(1));
        }
        AppEvent::Usage(report) => model.usage = Some(report),
        AppEvent::Telemetry(status) => model.telemetry = Some(status),
        AppEvent::GitActivity(calendar) => model.git_activity = Some(calendar),
        AppEvent::System(sample) => {
            if model.load.len() == LOAD_SAMPLES {
                model.load.pop_front();
            }
            model.load.push_back(sample);
        }
        AppEvent::Volumes(volumes) => model.volumes = volumes,
    }
    effects
}

/// Whether `event` means new entries in the log.
fn adds_log_entries(event: &AppEvent) -> bool {
    match event {
        AppEvent::Job(job) => job.state.is_finished(),
        AppEvent::RepoUpdated(_)
        | AppEvent::Workspaces {
            source: ReportSource::Sync,
            ..
        } => true,
        _ => false,
    }
}

/// A complete workspace report replaces the old one and ends scan and sync.
fn on_workspaces(model: &mut Model, reports: Vec<WorkspaceReport>, source: ReportSource) {
    if source == ReportSource::Sync {
        model.last_sync = Some(model.now);
    }
    model.mark_fast_forwards(reports.iter().filter_map(|w| w.repos.as_ref()).flatten());
    model.workspaces = reports;
    model.syncing = false;
    model.scan = None;
}

fn on_scanned(model: &mut Model, workspace: &WorkspacePath, report: RepoReport) {
    if let Some(scan) = &mut model.scan {
        scan.done = (scan.done + 1).min(scan.total);
    }
    model.mark_fast_forwards([&report]);
    let entry = model
        .workspaces
        .iter_mut()
        .find(|w| w.workspace == *workspace);
    if let Some(entry) = entry {
        let repos = entry.repos.get_or_insert_default();
        match repos.binary_search_by(|existing| existing.repo.cmp(&report.repo)) {
            Ok(position) => repos[position] = report,
            Err(position) => repos.insert(position, report),
        }
    }
}

fn on_repo(model: &mut Model, report: RepoReport) {
    model.mark_fast_forwards([&report]);
    if let Some(bulk) = &mut model.bulk {
        bulk.repo_updated(&report, model.now);
    }
    if let Some(notice) = &mut model.fast_forward
        && notice.repo == report.repo
    {
        notice.result = Some(report.state.clone());
        notice.at = Some(model.now);
    }
    let slot = model
        .workspaces
        .iter_mut()
        .filter_map(|w| w.repos.as_mut())
        .flatten()
        .find(|r| r.repo == report.repo);
    if let Some(slot) = slot {
        *slot = report;
    }
}

/// Keeps running and finished jobs apart.
fn on_job(model: &mut Model, job: JobUpdate) {
    if let Some(bulk) = &mut model.bulk {
        bulk.job_changed(&job, model.now);
    }
    if job.state == JobState::Succeeded
        && let Some(version) = app_update(&job.target)
    {
        model.installed = Some(version.clone());
    }
    if job.state.is_finished() {
        model.jobs.remove(&job.id);
        model.finished_jobs.insert(job.id, job);
    } else {
        model.jobs.insert(job.id, job);
    }
}

fn clamp_updates(model: &mut Model) {
    let count = model.update_rows().len();
    model.update_selected = model.update_selected.min(count.saturating_sub(1));
}
