//! Behaviour of the window: keys against the model, and every view drawn in
//! a test window.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::FutureExt;
use futures::future::BoxFuture;
use gpui::{TestAppContext, VisualTestContext, WindowHandle, px, size};
use hud_application::ports::updates::DownloadProgress;
use hud_application::settings::{InitialSetup, Settings, SettingsChange, ThemePreference};
use hud_application::usecases::updates::{JobId, JobState, JobUpdate};
use hud_application::usecases::workspaces::RepoState;
use hud_application::{AppEvent, Command, SettingsCommand, UpdateCommand, WorkspaceCommand};
use hud_domain::update::{InstallTarget, PackageName};
use jiff::Timestamp;
use tokio::sync::mpsc;

use crate::app::{Connection, HudWindow, Launch, Start};
use crate::keys::{self, Key};
use crate::log::{self, Filter};
use crate::model::{Dialog, Environment, Model, Section};
use crate::overview::{self, Notice};
use crate::theme::Appearance;
use crate::update::{Effect, Msg, update};
use crate::{Host, Language, menu, repos};

#[path = "../examples/support/sample.rs"]
mod sample;

fn noon() -> Timestamp {
    "2026-12-23T12:00:00Z".parse().expect("BUG: fixed time")
}

fn environment(language: Language) -> Environment {
    Environment {
        version: "0.0.0",
        config: PathBuf::from("/Users/sample/.config/hud/config.toml"),
        home: PathBuf::from(sample::HOME),
        time_zone: jiff::tz::TimeZone::UTC,
        system_language: language,
    }
}

fn quiet() -> Model {
    Model::new(
        environment(Language::En),
        sample::settings().expect("BUG: valid sample"),
        Appearance::Light,
        Instant::now(),
        noon(),
    )
}

/// A model that has seen everything the agents report in the sample.
fn busy() -> Model {
    let mut model = quiet();
    for event in sample::events(noon()).expect("BUG: valid sample") {
        report(&mut model, event);
    }
    model
}

fn report(model: &mut Model, event: AppEvent) {
    update(model, Msg::App(Box::new(event)));
}

/// Presses a key; single characters also type themselves.
fn press(model: &mut Model, name: &str) -> Vec<Effect> {
    let text = (name.chars().count() == 1).then_some(name);
    let key = Key {
        name,
        text,
        ..Key::default()
    };
    keys::message(model, key).map_or_default(|msg| update(model, msg))
}

fn in_section(section: Section) -> Model {
    let mut model = busy();
    update(&mut model, Msg::Open(section));
    model
}

fn selected_repo(model: &Model) -> String {
    let rows = repos::rows(model);
    repos::selected_index(model, &rows)
        .and_then(|index| rows[index].repo())
        .map_or_default(|report| model.repo_label(&report.repo))
}

fn commands(effects: Vec<Effect>) -> Vec<Command> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            Effect::Run(command) => Some(command),
            Effect::Reveal | Effect::Scroll(_) | Effect::PickFolder | Effect::Quit => None,
        })
        .collect()
}

fn job(model: &Model, id: u64, name: &str, state: JobState) -> AppEvent {
    let target = model
        .update_rows()
        .into_iter()
        .find(|target| matches!(target, InstallTarget::Package(p) if p.name.as_str() == name))
        .expect("BUG: package is in the sample");
    AppEvent::Job(JobUpdate {
        id: JobId(id),
        target,
        state,
    })
}

#[test]
fn update_everything_asks_first_and_skips_pinned_packages() {
    let mut model = busy();
    assert_eq!(press(&mut model, "a"), Vec::new());
    let Some(Dialog::Everything { repos, targets }) = model.dialog.clone() else {
        panic!("expected a question, got {:?}", model.dialog);
    };
    assert_eq!(repos.len(), 3);
    // 4 of 5 Homebrew packages, 4 npm packages and the skills.
    assert_eq!(targets.len(), 9);

    let sent = commands(press(&mut model, "enter"));
    let fast_forwards = repos
        .into_iter()
        .map(|repo| Command::Workspaces(WorkspaceCommand::FastForward(repo)));
    let install = Command::Updates(UpdateCommand::InstallAll {
        targets,
        confirmed: true,
    });
    assert_eq!(sent, fast_forwards.chain([install]).collect::<Vec<_>>());
    assert_eq!(model.dialog, None);
}

#[test]
fn escape_closes_a_question_without_any_command() {
    let mut model = in_section(Section::Updates);
    press(&mut model, "a");
    assert!(matches!(model.dialog, Some(Dialog::InstallAll(_))));
    assert_eq!(press(&mut model, "escape"), Vec::new());
    assert_eq!(model.dialog, None);
}

#[test]
fn a_dialog_keeps_keys_from_the_section_behind_it() {
    let mut model = in_section(Section::Updates);
    press(&mut model, "u");
    let dialog = model.dialog.clone();
    for name in ["r", "down", "tab", "q"] {
        assert_eq!(press(&mut model, name), Vec::new());
    }
    assert_eq!(model.dialog, dialog);
    assert_eq!(model.update_selected, 0);
}

#[test]
fn installing_one_update_needs_a_confirmation() {
    let mut model = in_section(Section::Updates);
    press(&mut model, "down");
    assert_eq!(press(&mut model, "enter"), Vec::new());
    let target = model.update_rows()[1].clone();
    assert_eq!(model.dialog, Some(Dialog::Install(target.clone())));
    assert_eq!(
        commands(press(&mut model, "enter")),
        vec![Command::Updates(UpdateCommand::Install {
            target,
            confirmed: true,
        })]
    );
}

#[test]
fn a_package_already_being_downloaded_is_not_offered_again() {
    let mut model = in_section(Section::Updates);
    let progress = DownloadProgress {
        fetched: 1,
        total: None,
    };
    let event = job(&model, 1, "firefox", JobState::Downloading(progress));
    report(&mut model, event);
    press(&mut model, "u");
    assert_eq!(model.dialog, None);
    assert_eq!(model.installable().len(), 8);
}

#[test]
fn quitting_asks_while_installations_run_and_can_wait_for_them() {
    let mut model = in_section(Section::Updates);
    let event = job(&model, 1, "wget", JobState::Installing);
    report(&mut model, event);
    assert_eq!(press(&mut model, "q"), Vec::new());
    assert_eq!(model.dialog, Some(Dialog::Quit));

    let sent = commands(press(&mut model, "enter"));
    assert_eq!(sent, vec![Command::Updates(UpdateCommand::Drain)]);
    assert!(model.quit_when_done && !model.quitting);

    let event = job(&model, 1, "wget", JobState::Succeeded);
    report(&mut model, event);
    let effects = update(&mut model, Msg::App(Box::new(AppEvent::JobsFinished)));
    assert_eq!(effects, vec![Effect::Quit]);
}

#[test]
fn only_an_upgrade_of_the_app_itself_asks_for_a_restart() {
    let mut model = in_section(Section::Updates);
    let event = job(&model, 1, "wget", JobState::Succeeded);
    report(&mut model, event.clone());
    assert_eq!(model.installed, None);

    let AppEvent::Job(mut upgrade) = event else {
        panic!("expected a job");
    };
    let InstallTarget::Package(package) = &mut upgrade.target else {
        panic!("expected a package");
    };
    package.name = PackageName::try_from("nimble-123/tap/hud-app".to_owned()).expect("BUG: name");
    let latest = package.latest.clone();
    report(&mut model, AppEvent::Job(upgrade));
    assert_eq!(model.installed, Some(latest));
}

#[test]
fn quitting_without_installations_does_not_ask() {
    assert_eq!(press(&mut busy(), "q"), vec![Effect::Quit]);
}

#[test]
fn workspaces_show_deviations_first_and_everything_on_request() {
    let mut model = in_section(Section::Workspaces);
    let shown = |model: &Model| {
        repos::rows(model)
            .iter()
            .filter(|r| r.repo().is_some())
            .count()
    };
    // 7 that deviate and the group one of them belongs to.
    assert_eq!(shown(&model), 8);
    press(&mut model, "v");
    assert_eq!(shown(&model), 72);
}

#[test]
fn typing_in_the_search_filters_and_does_not_trigger_shortcuts() {
    let mut model = in_section(Section::Workspaces);
    press(&mut model, "/");
    for letter in ["t", "a", "k"] {
        assert_eq!(press(&mut model, letter), Vec::new());
    }
    assert_eq!(model.repos.query, "tak");
    assert_eq!(selected_repo(&model), "takt");
    press(&mut model, "escape");
    assert!(model.repos.query.is_empty() && !model.repos.searching);
}

#[test]
fn a_fast_forward_is_reported_and_its_counts_are_current() {
    let mut model = in_section(Section::Workspaces);
    while selected_repo(&model) != "macos-hud" {
        press(&mut model, "down");
    }
    let sent = commands(press(&mut model, "f"));
    let [Command::Workspaces(WorkspaceCommand::FastForward(repo))] = sent.as_slice() else {
        panic!("expected a fast-forward, got {sent:?}");
    };
    assert!(model.is_fast_forwarding(repo));

    let mut updated = model
        .repo_reports()
        .find(|report| report.repo == *repo)
        .cloned()
        .expect("BUG: selected repository exists");
    updated.state = RepoState::FastForwarded(3);
    let status = repos::current_status(&updated).expect("BUG: sample has a status");
    assert_eq!(status.behind, 0);
    assert_eq!(
        status.head_oid,
        status.upstream.map(|upstream| upstream.oid)
    );

    report(&mut model, AppEvent::RepoUpdated(updated));
    assert!(!model.is_fast_forwarding(repo));
}

#[test]
fn the_selection_wraps_at_both_ends() {
    let mut model = in_section(Section::Updates);
    press(&mut model, "up");
    assert_eq!(model.update_selected, model.update_rows().len() - 1);
    press(&mut model, "down");
    assert_eq!(model.update_selected, 0);
}

#[test]
fn a_calm_machine_has_no_notices() {
    assert_eq!(overview::notices(&quiet()).len(), 0);
    assert_eq!(overview::notices(&busy()).len(), 9);
}

#[test]
fn notices_lead_with_the_most_severe() {
    let severity: Vec<_> = overview::notices(&busy())
        .into_iter()
        .map(|Notice { status, .. }| status)
        .collect();
    assert!(severity.is_sorted_by(|a, b| a >= b), "{severity:?}");
}

#[test]
fn the_problem_filter_leaves_out_successes() {
    let mut model = in_section(Section::Log);
    let all = log::visible(&model.actions, &model.log).len();
    update(&mut model, Msg::FilterLog(Filter::Problems));
    let problems = log::visible(&model.actions, &model.log);
    assert!(!problems.is_empty() && problems.len() < all);
}

#[test]
fn changing_a_setting_is_sent_and_applied_once_it_is_stored() {
    let mut model = in_section(Section::Settings);
    press(&mut model, "down");
    press(&mut model, "down");
    let sent = commands(press(&mut model, "right"));
    let change = SettingsChange::Theme(ThemePreference::Light);
    assert_eq!(
        sent,
        vec![Command::Settings(SettingsCommand::Change(change))]
    );
    let stored = Settings {
        theme: ThemePreference::Dark,
        ..model.preferences.clone()
    };
    report(&mut model, AppEvent::Settings(Box::new(stored)));
    assert_eq!(model.appearance, Appearance::Dark);
}

#[test]
fn removing_a_workspace_asks_first() {
    let mut model = in_section(Section::Settings);
    for _ in 0..3 {
        press(&mut model, "down");
    }
    assert_eq!(press(&mut model, "backspace"), Vec::new());
    assert!(matches!(model.dialog, Some(Dialog::RemoveWorkspace(_))));
}

/// Reports the sample and records what the window asks for.
#[derive(Default)]
struct FakeHost {
    requests: Arc<Mutex<Option<mpsc::Receiver<Vec<Command>>>>>,
    /// Keeps the channel of the agents open.
    events: Arc<Mutex<Option<mpsc::Sender<AppEvent>>>>,
    refuses: bool,
    /// The agents were stopped.
    stopped: Arc<AtomicBool>,
}

impl Host for FakeHost {
    fn save_setup(&self, setup: InitialSetup) -> BoxFuture<'static, Result<Settings, String>> {
        assert_eq!(setup.workspaces.len(), 1);
        async { sample::settings().map_err(|error| error.to_string()) }.boxed()
    }

    fn start(&self, _: Settings) -> BoxFuture<'static, Result<Connection, String>> {
        if self.refuses {
            return async { Err("database is locked".to_owned()) }.boxed();
        }
        let (events, received) = mpsc::channel(256);
        for event in sample::events(Timestamp::now()).expect("BUG: valid sample") {
            events.try_send(event).expect("BUG: room for the sample");
        }
        let (commands, requests) = mpsc::channel(16);
        *self.events.lock().expect("BUG: not poisoned") = Some(events);
        *self.requests.lock().expect("BUG: not poisoned") = Some(requests);
        let connection = Connection {
            commands,
            events: received,
            shutdown: {
                let stopped = Arc::clone(&self.stopped);
                async move { stopped.store(true, Ordering::SeqCst) }.boxed()
            },
        };
        async { Ok(connection) }.boxed()
    }
}

async fn window(
    host: FakeHost,
    start: Start,
    language: Language,
    cx: &mut TestAppContext,
) -> (WindowHandle<HudWindow>, VisualTestContext) {
    let environment = environment(language);
    let launch = Launch {
        version: environment.version,
        home: environment.home,
        config: environment.config,
        time_zone: environment.time_zone,
        system_language: language,
        start,
    };
    let opening = cx.update(|cx| {
        menu::bind_keys(cx);
        cx.open_window(gpui::WindowOptions::default(), |window, cx| {
            gpui::AppContext::new(cx, |cx| HudWindow::new(Arc::new(host), launch, window, cx))
        })
    });
    let handle = opening.await.expect("BUG: test window opens");
    let visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    (handle, visual)
}

fn ready() -> Start {
    Start::Ready(Box::new(sample::settings().expect("BUG: valid sample")))
}

#[gpui::test]
async fn every_section_and_dialog_draws_in_both_languages_and_widths(cx: &mut TestAppContext) {
    for language in [Language::De, Language::En] {
        let (_, mut cx) = window(FakeHost::default(), ready(), language, cx).await;
        for width in [1240., 820.] {
            cx.simulate_resize(size(px(width), px(620.)));
            for keys in [
                "cmd-1 a escape ? escape",
                "cmd-2 down down v s f",
                "cmd-3 down u escape a escape",
                "cmd-4 right t escape",
                "cmd-5 down enter f enter",
                "cmd-6 down down down backspace escape",
            ] {
                cx.simulate_keystrokes(keys);
                cx.run_until_parked();
            }
        }
    }
}

#[gpui::test]
async fn hovering_a_day_shows_its_date_and_count(cx: &mut TestAppContext) {
    let days = [
        ("ai-2026-12-21", "tooltip Mo, 21.12.2026: 5 Antworten"),
        ("ai-2026-12-22", "tooltip Di, 22.12.2026: keine Antworten"),
        ("git-2026-12-23", "tooltip Mi, 23.12.2026: 1 Commit"),
    ];
    let (handle, mut cx) = window(FakeHost::default(), ready(), Language::De, cx).await;
    cx.simulate_resize(size(px(1240.), px(1200.)));
    handle
        .update(&mut cx, |window, _, cx| {
            let model = window.model_mut().expect("BUG: main window is open");
            let calendar = |days| hud_domain::activity::ActivityCalendar {
                first_day: jiff::civil::date(2026, 12, 21),
                days,
            };
            model.git_activity = Some(calendar(vec![0, 0, 1]));
            let usage = model.usage.as_mut().expect("BUG: usage is in the sample");
            usage.calendar = calendar(vec![5, 0, 2]);
            cx.notify();
        })
        .expect("BUG: window is open");
    cx.run_until_parked();
    for (index, (day, _)) in days.into_iter().enumerate() {
        let cell = cx.debug_bounds(day).expect("BUG: day is drawn");
        cx.simulate_mouse_move(cell.center(), None, gpui::Modifiers::default());
        cx.run_until_parked();
        for (other, (_, text)) in days.into_iter().enumerate() {
            let shown = cx.debug_bounds(text).is_some();
            assert_eq!(shown, other == index, "{text} while over {day}");
        }
    }
    cx.simulate_mouse_move(
        gpui::point(px(1.), px(1.)),
        None,
        gpui::Modifiers::default(),
    );
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds(days[2].1), None);
}

#[gpui::test]
async fn a_shortcut_opens_a_section_and_requests_reach_the_agents(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    let requests = Arc::clone(&host.requests);
    let (handle, mut cx) = window(host, ready(), Language::En, cx).await;
    cx.simulate_keystrokes("cmd-3 a enter");
    let section = handle
        .update(&mut cx, |window, _, _| {
            window.model().map(|model| model.section)
        })
        .expect("BUG: window is open");
    assert_eq!(section, Some(Section::Updates));
    let mut requests = requests
        .lock()
        .expect("BUG: not poisoned")
        .take()
        .expect("BUG: agents were started");
    let mut sent = Vec::new();
    while let Ok(batch) = requests.try_recv() {
        sent.extend(batch);
    }
    assert!(
        matches!(
            sent.last(),
            Some(Command::Updates(UpdateCommand::InstallAll { .. }))
        ),
        "{sent:?}"
    );
}

#[gpui::test]
async fn requests_wait_while_the_agents_are_busy(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    let requests = Arc::clone(&host.requests);
    let (_, mut cx) = window(host, ready(), Language::En, cx).await;
    let mut requests = requests
        .lock()
        .expect("BUG: not poisoned")
        .take()
        .expect("BUG: agents were started");
    while requests.try_recv().is_ok() {}
    // Every look at the log asks for its entries; the channel holds 16.
    for _ in 0..40 {
        cx.simulate_keystrokes("cmd-5 cmd-1");
    }
    let mut batches = 0;
    loop {
        cx.run_until_parked();
        if requests.try_recv().is_err() {
            break;
        }
        batches += 1;
    }
    assert_eq!(batches, 40);
}

#[gpui::test]
async fn menu_items_work_without_an_active_window(cx: &mut TestAppContext) {
    let (handle, mut cx) = window(FakeHost::default(), ready(), Language::En, cx).await;
    cx.deactivate_window();
    cx.update(|_, cx| cx.dispatch_action(&menu::ShowUpdates));
    cx.run_until_parked();
    let section = handle
        .update(&mut cx, |window, _, _| {
            window.model().map(|model| model.section)
        })
        .expect("BUG: window is open");
    assert_eq!(section, Some(Section::Updates));
}

#[gpui::test]
async fn quitting_from_outside_stops_the_agents(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    let stopped = Arc::clone(&host.stopped);
    let _window = window(host, ready(), Language::En, cx).await;
    assert!(!stopped.load(Ordering::SeqCst));
    cx.update(gpui::App::shutdown);
    assert!(stopped.load(Ordering::SeqCst));
}

#[gpui::test]
async fn the_setup_leads_to_the_main_window(cx: &mut TestAppContext) {
    let start = Start::Setup {
        suggestions: vec!["~/oss".to_owned()],
        claude_used: true,
        codex_used: false,
    };
    let (handle, mut cx) = window(FakeHost::default(), start, Language::De, cx).await;
    let is_main = |cx: &mut VisualTestContext| {
        handle
            .update(cx, |window, _, _| window.model().is_some())
            .expect("BUG: window is open")
    };
    // Without a folder there is nothing to continue with.
    cx.simulate_keystrokes("enter enter");
    assert!(!is_main(&mut cx));
    cx.simulate_keystrokes("1 enter enter");
    cx.run_until_parked();
    assert!(is_main(&mut cx));
}

#[gpui::test]
async fn a_failed_start_is_shown_instead_of_the_main_window(cx: &mut TestAppContext) {
    let host = FakeHost {
        refuses: true,
        ..FakeHost::default()
    };
    let (handle, mut cx) = window(host, ready(), Language::De, cx).await;
    let failure = handle
        .update(&mut cx, |window, _, _| window.failure().map(str::to_owned))
        .expect("BUG: window is open");
    assert_eq!(failure.as_deref(), Some("database is locked"));
}

#[test]
fn a_notice_disappears_after_a_while() {
    let mut model = in_section(Section::Workspaces);
    let repo = model.repo_reports().next().cloned().expect("BUG: sample");
    update(&mut model, Msg::FastForward(repo.repo.clone()));
    report(&mut model, AppEvent::RepoUpdated(repo));
    assert!(model.fast_forward.is_some());
    let later = model.now + Duration::from_secs(60);
    update(&mut model, Msg::Tick(later, noon()));
    assert!(model.fast_forward.is_none());
}
