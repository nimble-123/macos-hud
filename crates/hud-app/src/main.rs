//! hud as a macOS app: composition root of the window UI.
//!
//! GPUI owns the main thread; the agents run on a Tokio runtime next to it.

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Context;
use futures::future::BoxFuture;
use hud_application::Command;
use hud_application::settings::{InitialSetup, Settings, SettingsStore};
use hud_gui::{Assets, Connection, Host, Language, Launch, Start, open};
use hud_infrastructure::config::TomlSettings;
use hud_runtime::{
    Background, Locations, Prepared, claude_used, codex_used, config_store, home_dir, init_logging,
    load_settings, login_environment, workspace_suggestions,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc;

/// User actions waiting for the agents; more than a person can queue up.
const PENDING_ACTIONS: usize = 64;

/// Runs what the window asks for on the Tokio runtime.
struct Runtime {
    handle: Handle,
    config: TomlSettings,
    locations: Locations,
    /// Taken by the first start.
    prepared: Mutex<Option<Prepared>>,
}

impl Runtime {
    fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> BoxFuture<'static, Result<T, String>> {
        let task = self.handle.spawn(work);
        Box::pin(async move { task.await.unwrap_or_else(|error| Err(error.to_string())) })
    }
}

impl Host for Runtime {
    fn save_setup(&self, setup: InitialSetup) -> BoxFuture<'static, Result<Settings, String>> {
        let config = self.config.clone();
        self.run(async move {
            let saved = config.apply_setup(&setup).await.map_err(|e| describe(&e))?;
            tracing::info!(workspaces = saved.workspaces.len(), "setup saved");
            Ok(saved)
        })
    }

    fn start(&self, settings: Settings) -> BoxFuture<'static, Result<Connection, String>> {
        let config = self.config.clone();
        let handle = self.handle.clone();
        let locations = self.locations.clone();
        let prepared = self
            .prepared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.run(async move {
            let prepared = prepared.unwrap_or_default();
            let background = hud_runtime::start(settings, config, prepared, &locations)
                .await
                .map_err(|e| describe(&e))?;
            Ok(connect(background, &handle))
        })
    }
}

/// An error with everything that caused it, on one line.
fn describe(error: &dyn std::error::Error) -> String {
    let causes = std::iter::successors(error.source(), |cause| cause.source());
    std::iter::once(error.to_string())
        .chain(causes.map(ToString::to_string))
        .collect::<Vec<_>>()
        .join(": ")
}

fn connect(background: Background, handle: &Handle) -> Connection {
    let Background {
        commands: router,
        events,
        agents,
    } = background;
    let (commands, mut requests) = mpsc::channel::<Vec<Command>>(PENDING_ACTIONS);
    let forwarding = handle.spawn(async move {
        while let Some(batch) = requests.recv().await {
            for command in batch {
                if let Err(error) = router.send(command).await {
                    tracing::warn!(%error, "request not delivered");
                }
            }
        }
    });
    let handle = handle.clone();
    Connection {
        commands,
        events,
        shutdown: Box::pin(async move {
            // The router keeps the agents' command channels open.
            forwarding.abort();
            if let Err(error) = handle.spawn(agents.shutdown()).await {
                tracing::warn!(%error, "agents did not stop cleanly");
            }
            tracing::info!("stopping hud");
        }),
    }
}

fn system_language() -> Language {
    sys_locale::get_locale().map_or(Language::En, |locale| Language::from_locale(&locale))
}

fn main() -> anyhow::Result<()> {
    let home = home_dir()?;
    // Without a terminal nobody would see why hud did not open, so it does
    // without a log.
    let _log_guard = init_logging(&home, "hud-app.log").ok();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting hud");

    let runtime = tokio::runtime::Runtime::new().context("failed to start the runtime")?;
    let (locations, prepared) = runtime.block_on(login_environment(home.clone()));
    let config = config_store(&locations);
    // An app has no terminal to print to, so the window shows what is wrong.
    let start = match runtime.block_on(load_settings(&config)) {
        Ok(settings) if settings.needs_setup() => Start::Setup {
            suggestions: workspace_suggestions(&home),
            claude_used: claude_used(&locations),
            codex_used: codex_used(&locations),
        },
        Ok(settings) => Start::Ready(Box::new(settings)),
        Err(error) => Start::Failed(describe(&error)),
    };
    let launch = Launch {
        version: env!("CARGO_PKG_VERSION"),
        config: config.path().to_path_buf(),
        home,
        time_zone: jiff::tz::TimeZone::system(),
        system_language: system_language(),
        start,
    };
    let host = Arc::new(Runtime {
        handle: runtime.handle().clone(),
        config,
        locations,
        prepared: Mutex::new(Some(prepared)),
    });
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| open(host, launch, cx));
    Ok(())
}
