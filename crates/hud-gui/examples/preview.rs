//! Shows the window with made-up data; nothing is read, started or changed.
//!
//! `cargo run -p hud-gui --example preview -- [de|en] [setup|failed|scan|calm]`

#[path = "support/sample.rs"]
mod sample;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::future::BoxFuture;
use hud_application::ports::updates::DownloadProgress;
use hud_application::settings::{InitialSetup, Settings, SettingsChange};
use hud_application::usecases::updates::{JobId, JobState, JobUpdate};
use hud_application::usecases::workspaces::RepoState;
use hud_application::{AppEvent, Command, SettingsCommand, UpdateCommand, WorkspaceCommand};
use hud_domain::update::{InstallTarget, SourceId};
use hud_gui::{Assets, Connection, Host, Language, Launch, Start, open};
use jiff::Timestamp;
use tokio::sync::mpsc;

/// Answers commands the way the agents would.
#[derive(Clone)]
struct Preview {
    runtime: tokio::runtime::Handle,
    scene: String,
}

impl Host for Preview {
    fn save_setup(&self, _: InitialSetup) -> BoxFuture<'static, Result<Settings, String>> {
        Box::pin(async { sample::settings().map_err(|error| error.to_string()) })
    }

    fn start(&self, settings: Settings) -> BoxFuture<'static, Result<Connection, String>> {
        let preview = self.clone();
        Box::pin(async move {
            let sampled = sample::events(Timestamp::now()).map_err(|error| error.to_string())?;
            let (events, received) = mpsc::channel(256);
            let (commands, requests) = mpsc::channel(16);
            let scene = preview.scene.clone();
            preview
                .runtime
                .spawn(answer(settings, sampled, scene, requests, events));
            Ok(Connection {
                commands,
                events: received,
                shutdown: Box::pin(async {}),
            })
        })
    }
}

async fn answer(
    mut settings: Settings,
    sampled: Vec<AppEvent>,
    scene: String,
    mut requests: mpsc::Receiver<Vec<Command>>,
    events: mpsc::Sender<AppEvent>,
) {
    let mut reports = Vec::new();
    for event in sampled {
        if let AppEvent::Workspaces { reports: all, .. } = &event {
            reports.clone_from(all);
        }
        let keep = match scene.as_str() {
            "calm" => !matches!(
                event,
                AppEvent::Workspaces { .. }
                    | AppEvent::Updates(_)
                    | AppEvent::Actions(_)
                    | AppEvent::Volumes(_)
            ),
            _ => true,
        };
        if keep && events.send(event).await.is_err() {
            return;
        }
    }
    if scene == "scan" {
        let scan = AppEvent::ScanStarted {
            total: 72,
            fetch: true,
        };
        if events.send(scan).await.is_err() {
            return;
        }
    }
    let mut jobs = 0;
    while let Some(commands) = requests.recv().await {
        for command in commands {
            match command {
                Command::Settings(SettingsCommand::Change(change)) => {
                    apply(&mut settings, change);
                    let changed = AppEvent::Settings(Box::new(settings.clone()));
                    events.send(changed).await.ok();
                }
                Command::Workspaces(WorkspaceCommand::FastForward(repo)) => {
                    let found = reports
                        .iter()
                        .filter_map(|workspace| workspace.repos.as_ref())
                        .flatten()
                        .find(|report| report.repo == repo)
                        .cloned();
                    if let Some(mut report) = found {
                        let events = events.clone();
                        tokio::spawn(async move {
                            tokio::time::sleep(Duration::from_secs(2)).await;
                            let behind = report.status.as_ref().map_or(0, |status| status.behind);
                            if matches!(report.state, RepoState::Behind(_)) {
                                report.state = RepoState::FastForwarded(behind);
                                if let Some(status) = &mut report.status {
                                    status.behind = 0;
                                }
                            }
                            events.send(AppEvent::RepoUpdated(report)).await.ok();
                        });
                    }
                }
                Command::Updates(UpdateCommand::Install { target, .. }) => {
                    jobs += 1;
                    tokio::spawn(run_job(JobId(jobs), target, events.clone()));
                }
                Command::Updates(UpdateCommand::InstallAll { targets, .. }) => {
                    for target in targets {
                        jobs += 1;
                        let events = events.clone();
                        let loads = matches!(&target, InstallTarget::Package(package)
                            if package.source == SourceId::Homebrew);
                        if loads {
                            tokio::spawn(run_joint_job(JobId(jobs), target, events));
                        } else {
                            tokio::spawn(run_job(JobId(jobs), target, events));
                        }
                    }
                }
                Command::Workspaces(_)
                | Command::Updates(_)
                | Command::Settings(_)
                | Command::Log(_)
                | Command::Telemetry(_) => {}
            }
        }
    }
}

async fn run_job(id: JobId, target: InstallTarget, events: mpsc::Sender<AppEvent>) {
    let last = match &target {
        InstallTarget::Package(package) if package.name.as_str() == "zoom" => {
            JobState::NeedsInteraction
        }
        InstallTarget::Package(package) if package.name.as_str() == "wrangler" => {
            JobState::Failed("npm error code EACCES\nnpm error syscall mkdir".to_owned())
        }
        InstallTarget::Package(_) | InstallTarget::AllSkills => JobState::Succeeded,
    };
    for (state, wait) in [(JobState::Queued, id.0), (JobState::Running, 6), (last, 0)] {
        let job = JobUpdate {
            id,
            target: target.clone(),
            state,
        };
        if events.send(AppEvent::Job(job)).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// Homebrew loads every package first and installs them one by one then.
async fn run_joint_job(id: JobId, target: InstallTarget, events: mpsc::Sender<AppEvent>) {
    let total = 40_000_000 * id.0;
    let loading = (0..=id.0 * 10).map(|step| {
        let fetched = 4_000_000 * step;
        let total = (id.0 != 3).then_some(total);
        let progress = DownloadProgress { fetched, total };
        (JobState::Downloading(progress), 200)
    });
    let installing = [
        (JobState::Downloaded, 9_000 + 1_000 * id.0),
        (JobState::Installing, 4_000),
        (JobState::Succeeded, 0),
    ];
    for (state, wait) in loading.chain(installing) {
        let target = target.clone();
        let job = JobUpdate { id, target, state };
        if events.send(AppEvent::Job(job)).await.is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(wait)).await;
    }
}

fn apply(settings: &mut Settings, change: SettingsChange) {
    match change {
        SettingsChange::Language(language) => settings.language = language,
        SettingsChange::Theme(theme) => settings.theme = theme,
        SettingsChange::ScanDepth(depth) => settings.scan.max_depth = depth,
        SettingsChange::RemoveWorkspace(path) => {
            settings
                .workspaces
                .retain(|workspace| workspace.path != path);
        }
        SettingsChange::AutoFastForward { workspace, enabled } => settings
            .workspaces
            .iter_mut()
            .filter(|entry| entry.path == workspace)
            .for_each(|entry| entry.auto_fast_forward = enabled),
        SettingsChange::Icons(_)
        | SettingsChange::AddWorkspace(_)
        | SettingsChange::AutoInstall { .. }
        | SettingsChange::AiSource { .. }
        | SettingsChange::OverviewInsight { .. } => {}
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let language = if arguments.iter().any(|argument| argument == "en") {
        Language::En
    } else {
        Language::De
    };
    let scene = arguments
        .into_iter()
        .find(|argument| !matches!(argument.as_str(), "de" | "en"))
        .unwrap_or_default();
    let start = match scene.as_str() {
        "setup" => Start::Setup {
            suggestions: vec!["~/workspace/projects".into(), "~/oss".into(), "~/Developer".into()],
            claude_used: true,
            codex_used: false,
        },
        "failed" => Start::Failed("invalid settings in ~/.config/hud/config.toml: line 3, column 1: unknown field `themes`".into()),
        _ => Start::Ready(Box::new(sample::settings()?)),
    };
    let runtime = tokio::runtime::Runtime::new()?;
    let host = Preview {
        runtime: runtime.handle().clone(),
        scene,
    };
    let launch = Launch {
        version: env!("CARGO_PKG_VERSION"),
        home: PathBuf::from(sample::HOME),
        config: PathBuf::from(sample::HOME).join(".config/hud/config.toml"),
        time_zone: jiff::tz::TimeZone::system(),
        system_language: language,
        start,
    };
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| open(Arc::new(host), launch, cx));
    Ok(())
}
