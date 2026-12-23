//! hud binary: composition root, terminal lifecycle and event loop.

mod cli;
mod environment;
mod reset;
mod terminal;

use std::path::Path;
use std::time::Duration;

use anyhow::Context;
use crossterm::event::EventStream;
use futures::StreamExt;
use hud_application::AppEvent;
use hud_application::settings::{IconPreference, InitialSetup, Settings, SettingsStore};
use hud_infrastructure::config::TomlSettings;
use hud_runtime::{
    Locations, Prepared, Router, codex_used, config_store, database_path, home_dir, init_logging,
    load_settings, workspace_suggestions,
};
use hud_tui::{
    IconSet, Model, Msg, SetupModel, SetupOutcome, update, update_setup, view, view_setup,
};
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;

const RENDER_TICK: Duration = Duration::from_millis(250);

#[tokio::main]
async fn main() -> anyhow::Result<std::process::ExitCode> {
    match cli::parse(std::env::args().skip(1)) {
        cli::Action::Run => {}
        cli::Action::Print(text) => {
            println!("{text}");
            return Ok(std::process::ExitCode::SUCCESS);
        }
        cli::Action::Fail(text) => {
            eprintln!("{text}");
            return Ok(std::process::ExitCode::from(2));
        }
        cli::Action::Reset(choice) => return run_reset(choice),
    }

    let home = home_dir()?;
    let _log_guard = init_logging(&home, "hud.log").context("failed to initialise logging")?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting hud");

    let locations = Locations::from_process(home.clone());
    let config = config_store(&locations);
    // Invalid settings stop hud before the terminal is taken over, so the
    // error stays readable in the shell.
    let preferences = load_settings(&config).await?;

    let prepared = Prepared::new();

    let system = environment::system();
    let settings = hud_tui::UiSettings::resolve(&preferences, system, environment::color_depth());
    let mut session = terminal::Session::enter().context("failed to prepare the terminal")?;
    let (preferences, settings) = if preferences.needs_setup() {
        match ensure_setup(&mut session, &config, &home, &locations, settings).await {
            Ok(Some(done)) => done,
            Ok(None) => {
                drop(session);
                tracing::info!("setup cancelled, nothing written");
                return Ok(std::process::ExitCode::SUCCESS);
            }
            Err(error) => {
                // Leave the alternate screen first so the message stays readable.
                drop(session);
                return Err(error);
            }
        }
    } else {
        (preferences, settings)
    };

    let mut background = hud_runtime::start(preferences, config, prepared, &locations).await?;
    let result = run(
        session.terminal(),
        Model::new(settings)
            .with_system(system)
            .with_time_zone(jiff::tz::TimeZone::system())
            .with_version(env!("CARGO_PKG_VERSION")),
        &mut background.events,
        &background.commands,
    )
    .await;
    drop(session);

    drop(background.commands);
    background.agents.shutdown().await;
    tracing::info!("stopping hud");
    result.map(|()| std::process::ExitCode::SUCCESS)
}

/// Deletes the chosen files after confirmation; never starts the UI.
fn run_reset(choice: cli::Reset) -> anyhow::Result<std::process::ExitCode> {
    use std::io::IsTerminal;
    let config = config_store(&Locations::from_process(home_dir()?));
    let paths = reset::targets(choice, config.path(), &database_path()?);
    if !choice.yes {
        // Without a terminal nobody can answer; deleting anyway would be a surprise.
        if !std::io::stdin().is_terminal() {
            eprintln!("refusing to delete without confirmation; pass --yes");
            return Ok(std::process::ExitCode::from(2));
        }
        let warning = choice.data.then_some(reset::DATA_WARNING);
        if !reset::confirm(&paths, warning, std::io::stdin().lock(), std::io::stdout())? {
            println!("Nothing deleted.");
            return Ok(std::process::ExitCode::SUCCESS);
        }
    }
    for (path, removal) in reset::remove(&paths)? {
        match removal {
            reset::Removal::Deleted => println!("deleted  {}", path.display()),
            reset::Removal::Missing => println!("missing  {}", path.display()),
        }
    }
    Ok(std::process::ExitCode::SUCCESS)
}

/// Runs the first-run setup; `None` when the user cancelled it.
async fn ensure_setup(
    session: &mut terminal::Session,
    config: &TomlSettings,
    home: &Path,
    locations: &Locations,
    mut settings: hud_tui::UiSettings,
) -> anyhow::Result<Option<(Settings, hud_tui::UiSettings)>> {
    // Codex is offered switched on only where it has been used.
    let mut setup = SetupModel::new(settings, workspace_suggestions(home), codex_used(locations));
    let SetupOutcome::Done(choice) = run_setup(session.terminal(), &mut setup).await? else {
        return Ok(None);
    };
    let initial = InitialSetup {
        workspaces: choice.workspaces,
        icons: Some(match choice.icons {
            IconSet::Unicode => IconPreference::Unicode,
            IconSet::Nerd => IconPreference::Nerd,
            IconSet::Ascii => IconPreference::Ascii,
        }),
        claude: choice.claude,
        codex: choice.codex,
    };
    let saved = config
        .apply_setup(&initial)
        .await
        .context("failed to save the setup")?;
    tracing::info!(workspaces = saved.workspaces.len(), "setup saved");
    settings.icons = choice.icons;
    Ok(Some((saved, settings)))
}

/// Runs the first-run setup until it is finished or cancelled.
async fn run_setup(
    terminal: &mut terminal::Tui,
    model: &mut SetupModel,
) -> anyhow::Result<SetupOutcome> {
    let mut input = EventStream::new();
    loop {
        terminal.draw(|frame| view_setup(model, frame))?;
        let Some(event) = input.next().await else {
            return Ok(SetupOutcome::Cancelled);
        };
        if let Some(msg) = Msg::from_terminal(&event?)
            && let Some(outcome) = update_setup(model, &msg)
        {
            return Ok(outcome);
        }
    }
}

async fn run(
    terminal: &mut terminal::Tui,
    mut model: Model,
    app_events: &mut mpsc::Receiver<AppEvent>,
    commands: &Router,
) -> anyhow::Result<()> {
    let mut input = EventStream::new();
    let size = terminal.size()?;
    let _ = update(&mut model, Msg::Resize(size.width, size.height));
    let mut render_tick = tokio::time::interval(RENDER_TICK);
    render_tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        terminal.draw(|frame| view(&model, frame))?;

        // All three branches are cancel-safe: EventStream::next, Receiver::recv
        // and Interval::tick lose nothing when another branch wins.
        let msg = tokio::select! {
            Some(event) = input.next() => match Msg::from_terminal(&event?) {
                Some(msg) => msg,
                None => continue,
            },
            Some(event) = app_events.recv() => Msg::App(event),
            _ = render_tick.tick() => Msg::Tick(std::time::Instant::now(), jiff::Timestamp::now()),
        };

        for command in update(&mut model, msg) {
            commands.send(command).await?;
        }
        if model.should_quit() {
            return Ok(());
        }
    }
}
