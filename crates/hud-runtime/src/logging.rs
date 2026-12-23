//! File logging under `~/Library/Logs/hud/`; stdout belongs to the UI.

use std::path::Path;

use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;

pub use tracing_appender::non_blocking::WorkerGuard;

use crate::RuntimeError;

const LOG_FILTER_ENV: &str = "HUD_LOG";
/// The UI framework reports every window and GPU at `info`.
const DEFAULT_FILTER: &str = "info,gpui=warn";
const KEEP_LOG_FILES: usize = 7;

/// Installs the global subscriber, writing to `<prefix>.<date>`. Keep the
/// guard alive until exit so buffered lines are flushed.
pub fn init(home: &Path, prefix: &str) -> Result<WorkerGuard, RuntimeError> {
    let directory = home.join("Library/Logs/hud");
    std::fs::create_dir_all(&directory).map_err(|source| RuntimeError::LogDirectory {
        path: directory.clone(),
        source,
    })?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix(prefix)
        .max_log_files(KEEP_LOG_FILES)
        .build(&directory)
        .map_err(RuntimeError::LogFile)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter =
        EnvFilter::try_from_env(LOG_FILTER_ENV).unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .init();
    Ok(guard)
}
