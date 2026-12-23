//! Composition root of hud: the only place where adapters meet use cases.
//!
//! Both binaries, the terminal UI and the macOS app, start the same agents
//! through this crate and differ only in how they show the events.

mod logging;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use hud_application::ports::store::StoreError;
use hud_application::ports::telemetry::ReceiverState;
use hud_application::ports::updates::UpdateSource;
use hud_application::ports::usage::UsageSource;
use hud_application::settings::{Settings, SettingsError, SettingsStore};
use hud_application::usecases::agent::WorkspaceAgent;
use hud_application::usecases::log::LogAgent;
use hud_application::usecases::settings::SettingsAgent;
use hud_application::usecases::system::SystemAgent;
use hud_application::usecases::telemetry::{TelemetryAgent, TelemetrySetupAgent};
use hud_application::usecases::updates::UpdatesAgent;
use hud_application::usecases::usage::UsageAgent;
use hud_application::{
    AppEvent, Command, LogCommand, SettingsCommand, TelemetryCommand, UpdateCommand,
    WorkspaceCommand,
};
use hud_infrastructure::claude_settings::ClaudeSettingsFile;
use hud_infrastructure::clock::SystemClock;
use hud_infrastructure::config::TomlSettings;
use hud_infrastructure::discovery::FsDiscovery;
use hud_infrastructure::git::GitCli;
use hud_infrastructure::otlp::OtlpReceiver;
use hud_infrastructure::process::{TERMINATE_GRACE, TokioProcessRunner, login_variables};
use hud_infrastructure::sqlite::SqliteStore;
use hud_infrastructure::system::SysinfoProbe;
use hud_infrastructure::updates::{brew::Brew, npm::NpmGlobal, skills::Skills};
use hud_infrastructure::usage::claude::ClaudeLogs;
use hud_infrastructure::usage::codex::CodexLogs;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

pub use logging::{WorkerGuard, init as init_logging};

/// Capacity of the channel from use cases to the UI (bounded for backpressure).
const APP_EVENT_CAPACITY: usize = 256;
/// Capacity of the channel from the UI to the use cases.
const COMMAND_CAPACITY: usize = 64;
/// Upper bound for waiting on background work when quitting: long enough for
/// cancelled tools to stop after SIGTERM, or to be killed after the grace.
const SHUTDOWN_GRACE: Duration = TERMINATE_GRACE.saturating_add(Duration::from_secs(3));
/// How often CPU, memory and processes are sampled (DESIGN.md §6).
const SYSTEM_INTERVAL: Duration = Duration::from_secs(2);
/// Free disk space changes slowly.
const VOLUME_INTERVAL: Duration = Duration::from_mins(1);
/// How often the AI logs are read again.
const USAGE_INTERVAL: Duration = Duration::from_secs(60);

/// Why hud could not start.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    /// `HOME` is not set.
    #[error("HOME is not set")]
    NoHome,
    /// The log directory could not be created.
    #[error("cannot create log directory {path}")]
    LogDirectory {
        /// Directory.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The log file could not be opened.
    #[error("cannot open log file")]
    LogFile(#[source] tracing_appender::rolling::InitError),
    /// The settings could not be read.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// The database could not be opened.
    #[error("failed to open the database")]
    Database(#[source] StoreError),
    /// An agent stopped, so it takes no more commands.
    #[error("background agent stopped")]
    AgentStopped,
}

/// The user's home directory.
pub fn home_dir() -> Result<PathBuf, RuntimeError> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or(RuntimeError::NoHome)
}

/// Where hud and the AI tools keep their files.
#[derive(Debug, Clone)]
pub struct Locations {
    home: PathBuf,
    /// `$XDG_CONFIG_HOME`
    config_home: Option<PathBuf>,
    /// `$CLAUDE_CONFIG_DIR`
    claude: Option<PathBuf>,
    /// `$CODEX_HOME`
    codex: Option<PathBuf>,
}

impl Locations {
    /// As the environment of this process says.
    #[must_use]
    pub fn from_process(home: PathBuf) -> Self {
        let variable = |name| std::env::var_os(name).map(PathBuf::from);
        Self {
            home,
            config_home: variable("XDG_CONFIG_HOME"),
            claude: variable("CLAUDE_CONFIG_DIR"),
            codex: variable("CODEX_HOME"),
        }
    }
}

/// Reads what the shell profile sets, for a process that no shell started:
/// macOS gives an app from the Finder neither `PATH` nor the directories.
///
/// Takes as long as the user's login shell needs, at most three seconds. Must
/// be called inside a Tokio runtime.
pub async fn login_environment(home: PathBuf) -> (Locations, Prepared) {
    let inherited = std::env::var_os("PATH").unwrap_or_default();
    let [path, config_home, claude, codex] = login_variables(
        &TokioProcessRunner::new(inherited.clone()),
        &login_shell(),
        ["PATH", "XDG_CONFIG_HOME", "CLAUDE_CONFIG_DIR", "CODEX_HOME"],
    )
    .await;
    let process = Locations::from_process(home);
    let locations = Locations {
        home: process.home,
        config_home: process.config_home.or(config_home.map(PathBuf::from)),
        claude: process.claude.or(claude.map(PathBuf::from)),
        codex: process.codex.or(codex.map(PathBuf::from)),
    };
    let runner = TokioProcessRunner::new(path.unwrap_or(inherited));
    (locations, Prepared::with_runner(runner))
}

fn login_shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_owned())
}

/// Starts every agent; `HOME` decides where database and logs are.
///
/// Must be called inside a Tokio runtime.
pub async fn start(
    preferences: Settings,
    config: TomlSettings,
    prepared: Prepared,
    locations: &Locations,
) -> Result<Background, RuntimeError> {
    let telemetry = bind_telemetry(&preferences).await;
    start_background(preferences, config, prepared, locations, telemetry)
}

/// The runner for external tools, resolving the login `PATH` in the background.
pub struct Prepared {
    runner: TokioProcessRunner,
    cancel: CancellationToken,
}

impl Prepared {
    /// Resolving the login shell PATH can take seconds; start it now and let
    /// the first external process wait for it instead of the UI.
    ///
    /// Must be called inside a Tokio runtime.
    #[must_use]
    pub fn new() -> Self {
        let prepared = Self::with_runner(TokioProcessRunner::with_login_path(
            login_shell(),
            std::env::var_os("PATH").unwrap_or_default(),
        ));
        tokio::spawn({
            let runner = prepared.runner.clone();
            async move {
                let _ = runner.path().await;
            }
        });
        prepared
    }

    fn with_runner(runner: TokioProcessRunner) -> Self {
        // One token stops everything at quit: agents and the tools they run.
        let cancel = CancellationToken::new();
        Self {
            runner: runner.with_cancel(cancel.clone(), TERMINATE_GRACE),
            cancel,
        }
    }
}

impl Default for Prepared {
    fn default() -> Self {
        Self::new()
    }
}

/// Background agents and the channels to talk to them.
pub struct Background {
    /// Takes the user's requests.
    pub commands: Router,
    /// What the agents report.
    pub events: mpsc::Receiver<AppEvent>,
    /// The running agents, to be stopped at quit.
    pub agents: Agents,
}

/// The running agents and the token that stops them.
pub struct Agents {
    cancel: CancellationToken,
    handles: Vec<tokio::task::JoinHandle<()>>,
}

impl Agents {
    /// Stops agents and running tools and waits for them, at most until the
    /// grace period for cancelled tools is over.
    ///
    /// Keep the event receiver until this is done, so a last report on the
    /// way is not an error for the agent that sends it.
    pub async fn shutdown(self) {
        self.cancel.cancel();
        if tokio::time::timeout(SHUTDOWN_GRACE, futures::future::join_all(self.handles))
            .await
            .is_err()
        {
            tracing::warn!("background work still running at exit");
        }
    }
}

/// Wires adapters into agents and spawns them.
fn start_background(
    preferences: Settings,
    config: TomlSettings,
    prepared: Prepared,
    locations: &Locations,
    telemetry: (ReceiverState, Option<OtlpReceiver>),
) -> Result<Background, RuntimeError> {
    let Prepared { runner, cancel } = prepared;
    let store = SqliteStore::open(&database_path()?, jiff::Timestamp::now())
        .map_err(RuntimeError::Database)?;
    let git_program = preferences
        .tools
        .git
        .as_ref()
        .map_or_else(|| "git".to_owned(), |path| path.display().to_string());
    // Tool paths and the enabled update sources are read once; changing them
    // needs a restart. AI sources follow the settings while hud runs.
    let sources = update_sources(&preferences, &runner);
    let usage_sources = usage_sources(locations);
    let telemetry_port = preferences.telemetry.port;
    let (current, watched) = watch::channel(preferences);
    let workspaces = WorkspaceAgent::new(
        GitCli::new(runner, git_program),
        FsDiscovery,
        store.clone(),
        store.clone(),
        SystemClock,
        watched.clone(),
        jiff::tz::TimeZone::system(),
    );
    let (events_tx, events) = mpsc::channel::<AppEvent>(APP_EVENT_CAPACITY);
    let (workspace_commands, workspace_rx) = mpsc::channel::<WorkspaceCommand>(COMMAND_CAPACITY);
    let (update_commands, update_rx) = mpsc::channel::<UpdateCommand>(COMMAND_CAPACITY);
    let (settings_commands, settings_rx) = mpsc::channel::<SettingsCommand>(COMMAND_CAPACITY);
    let (log_commands, log_rx) = mpsc::channel::<LogCommand>(COMMAND_CAPACITY);
    let (telemetry_commands, telemetry_rx) = mpsc::channel::<TelemetryCommand>(COMMAND_CAPACITY);
    let log = LogAgent::new(store.clone());
    let usage = UsageAgent::new(
        usage_sources,
        store.clone(),
        SystemClock,
        jiff::tz::TimeZone::system(),
        watched.clone(),
        USAGE_INTERVAL,
    );
    let updates = UpdatesAgent::new(
        sources,
        store.clone(),
        store.clone(),
        SystemClock,
        watched,
        events_tx.clone(),
    );
    let settings = SettingsAgent::new(config, current);
    let (receiver_state, receiver) = telemetry;
    tracing::info!(?receiver_state, "telemetry receiver");
    let setup = TelemetrySetupAgent::new(
        ClaudeSettingsFile::new(ClaudeSettingsFile::default_path(
            &locations.home,
            locations.claude.as_deref(),
        )),
        receiver_state,
        telemetry_port,
    );
    let mut handles = Vec::with_capacity(8);
    handles.push(tokio::spawn(setup.run(
        telemetry_rx,
        events_tx.clone(),
        cancel.clone(),
    )));
    if let Some(receiver) = receiver {
        let (points_tx, points_rx) = mpsc::channel(COMMAND_CAPACITY);
        handles.push(tokio::spawn(receiver.run(points_tx, cancel.clone())));
        handles.push(tokio::spawn(
            TelemetryAgent::new(store).run(points_rx, cancel.clone()),
        ));
    }
    handles.extend([
        tokio::spawn(settings.run(settings_rx, events_tx.clone(), cancel.clone())),
        tokio::spawn(log.run(log_rx, events_tx.clone(), cancel.clone())),
        tokio::spawn(usage.run(events_tx.clone(), cancel.clone())),
        tokio::spawn(
            SystemAgent::new(SysinfoProbe::default(), SYSTEM_INTERVAL, VOLUME_INTERVAL)
                .run(events_tx.clone(), cancel.clone()),
        ),
        tokio::spawn(workspaces.run(workspace_rx, events_tx, cancel.clone())),
        tokio::spawn(updates.run(update_rx, cancel.clone())),
    ]);
    Ok(Background {
        commands: Router {
            workspaces: workspace_commands,
            updates: update_commands,
            settings: settings_commands,
            log: log_commands,
            telemetry: telemetry_commands,
        },
        events,
        agents: Agents { cancel, handles },
    })
}

/// Hands each command to the agent that handles it.
#[derive(Clone)]
pub struct Router {
    workspaces: mpsc::Sender<WorkspaceCommand>,
    updates: mpsc::Sender<UpdateCommand>,
    settings: mpsc::Sender<SettingsCommand>,
    log: mpsc::Sender<LogCommand>,
    telemetry: mpsc::Sender<TelemetryCommand>,
}

impl Router {
    /// Hands `command` over, waiting while the agent's queue is full.
    pub async fn send(&self, command: Command) -> Result<(), RuntimeError> {
        let delivered = match command {
            Command::Workspaces(command) => self.workspaces.send(command).await.is_ok(),
            Command::Updates(command) => self.updates.send(command).await.is_ok(),
            Command::Settings(command) => self.settings.send(command).await.is_ok(),
            Command::Log(command) => self.log.send(command).await.is_ok(),
            Command::Telemetry(command) => self.telemetry.send(command).await.is_ok(),
        };
        if delivered {
            Ok(())
        } else {
            Err(RuntimeError::AgentStopped)
        }
    }
}

/// Opens the OTLP receiver if enabled; a taken port is a state, not an error.
async fn bind_telemetry(preferences: &Settings) -> (ReceiverState, Option<OtlpReceiver>) {
    let settings = preferences.telemetry;
    if !settings.enabled {
        return (ReceiverState::Off, None);
    }
    match OtlpReceiver::bind(settings.port).await {
        Ok(receiver) => (ReceiverState::Listening(receiver.port()), Some(receiver)),
        Err(error) => (
            ReceiverState::Unavailable {
                port: settings.port,
                reason: error.to_string(),
            },
            None,
        ),
    }
}

/// Every AI usage source; the agent reads those the settings switch on.
fn usage_sources(locations: &Locations) -> Vec<Arc<dyn UsageSource>> {
    vec![
        Arc::new(ClaudeLogs::new(claude_root(locations))),
        Arc::new(CodexLogs::new(codex_roots(locations))),
    ]
}

/// Where Claude Code keeps its sessions, honouring `$CLAUDE_CONFIG_DIR`.
fn claude_root(locations: &Locations) -> PathBuf {
    ClaudeLogs::default_root(&locations.home, locations.claude.as_deref())
}

/// Where Codex keeps its sessions, honouring `$CODEX_HOME`.
fn codex_roots(locations: &Locations) -> Vec<PathBuf> {
    CodexLogs::default_roots(&locations.home, locations.codex.as_deref())
}

/// Update sources in display order; Skills only when enabled in the config.
fn update_sources(
    preferences: &Settings,
    runner: &TokioProcessRunner,
) -> Vec<Arc<dyn UpdateSource>> {
    let program = |path: Option<&Path>, default: &str| {
        path.map_or_else(|| default.to_owned(), |path| path.display().to_string())
    };
    let npm = program(preferences.tools.npm.as_deref(), "npm");
    // npx lives next to npm; an explicit npm path implies its npx.
    let npx = preferences
        .tools
        .npm
        .as_deref()
        .and_then(Path::parent)
        .map_or_else(
            || "npx".to_owned(),
            |dir| dir.join("npx").display().to_string(),
        );
    let mut sources: Vec<Arc<dyn UpdateSource>> = vec![
        Arc::new(Brew::new(
            runner.clone(),
            program(preferences.tools.brew.as_deref(), "brew"),
        )),
        Arc::new(NpmGlobal::new(runner.clone(), npm)),
    ];
    if preferences.skills.enabled {
        sources.push(Arc::new(Skills::new(
            runner.clone(),
            npx,
            preferences.skills.cli_version.as_deref(),
        )));
    }
    sources
}

/// Whether Codex has written logs here; the setup offers it switched on only then.
#[must_use]
pub fn codex_used(locations: &Locations) -> bool {
    codex_roots(locations).iter().any(|root| root.is_dir())
}

/// Whether Claude Code has written logs here.
#[must_use]
pub fn claude_used(locations: &Locations) -> bool {
    claude_root(locations).is_dir()
}

/// The config file, honouring `$XDG_CONFIG_HOME`.
#[must_use]
pub fn config_store(locations: &Locations) -> TomlSettings {
    let home = &locations.home;
    TomlSettings::new(
        TomlSettings::default_path(home, locations.config_home.as_deref()),
        home.clone(),
    )
}

/// Folders below the home directory that commonly hold projects and exist.
#[must_use]
pub fn workspace_suggestions(home: &Path) -> Vec<String> {
    const CANDIDATES: [&str; 10] = [
        "workspace",
        "workspace/projects",
        "Projects",
        "projects",
        "Developer",
        "dev",
        "code",
        "src",
        "git",
        "repos",
    ];
    CANDIDATES
        .iter()
        .filter(|name| home.join(name).is_dir())
        .map(|name| format!("~/{name}"))
        .collect()
}

/// Reads the settings; a missing file yields the defaults.
pub async fn load_settings(store: &TomlSettings) -> Result<Settings, RuntimeError> {
    let settings = store.load().await?;
    tracing::info!(
        path = %store.path().display(),
        workspaces = settings.workspaces.len(),
        needs_setup = settings.needs_setup(),
        "loaded settings"
    );
    Ok(settings)
}

/// `~/Library/Application Support/hud/hud.db`.
pub fn database_path() -> Result<PathBuf, RuntimeError> {
    let home = home_dir()?;
    Ok(home.join("Library/Application Support/hud/hud.db"))
}
