//! Settings the window offers, in the order the keyboard moves through them.

use hud_application::settings::{
    AutoInstallKind, LanguagePreference, OverviewInsight, Settings, SettingsChange, ThemePreference,
};
use hud_domain::WorkspacePath;
use hud_domain::usage::Provider;

pub(crate) const LANGUAGES: [LanguagePreference; 3] = [
    LanguagePreference::Auto,
    LanguagePreference::De,
    LanguagePreference::En,
];
pub(crate) const THEMES: [ThemePreference; 3] = [
    ThemePreference::Auto,
    ThemePreference::Light,
    ThemePreference::Dark,
];
/// Deeper scans take noticeably longer.
pub(crate) const MAX_SCAN_DEPTH: u8 = 6;

/// One setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SettingsRow {
    Language,
    Theme,
    Workspace(WorkspacePath),
    AddWorkspace,
    ScanDepth,
    AutoInstall(AutoInstallKind),
    AiSource(Provider),
    Insight(OverviewInsight),
}

/// Every row, top to bottom, left column first.
pub(crate) fn rows(settings: &Settings) -> Vec<SettingsRow> {
    let mut rows = vec![SettingsRow::Language, SettingsRow::Theme];
    rows.extend(
        settings
            .workspaces
            .iter()
            .map(|workspace| SettingsRow::Workspace(workspace.path.clone())),
    );
    rows.extend([SettingsRow::AddWorkspace, SettingsRow::ScanDepth]);
    rows.extend(
        [
            AutoInstallKind::BrewFormulae,
            AutoInstallKind::BrewCasks,
            AutoInstallKind::Npm,
        ]
        .map(SettingsRow::AutoInstall),
    );
    rows.extend([Provider::Claude, Provider::Codex].map(SettingsRow::AiSource));
    rows.extend(
        [
            OverviewInsight::Unpushed,
            OverviewInsight::UpdateAttention,
            OverviewInsight::Problems,
            OverviewInsight::PlanLimits,
            OverviewInsight::Disk,
        ]
        .map(SettingsRow::Insight),
    );
    rows
}

/// Whether a switch is on; `None` for rows without a switch.
pub(crate) fn enabled(settings: &Settings, row: &SettingsRow) -> Option<bool> {
    match row {
        SettingsRow::Workspace(path) => settings
            .workspaces
            .iter()
            .find(|workspace| workspace.path == *path)
            .map(|workspace| workspace.auto_fast_forward),
        SettingsRow::AutoInstall(kind) => Some(match kind {
            AutoInstallKind::BrewFormulae => settings.auto_install.brew_formulae,
            AutoInstallKind::BrewCasks => settings.auto_install.brew_casks,
            AutoInstallKind::Npm => settings.auto_install.npm,
        }),
        SettingsRow::AiSource(provider) => Some(settings.reads(*provider)),
        SettingsRow::Insight(insight) => Some(settings.overview.shows(*insight)),
        SettingsRow::Language
        | SettingsRow::Theme
        | SettingsRow::AddWorkspace
        | SettingsRow::ScanDepth => None,
    }
}

/// The change that flips a switch or moves a choice by `step`.
pub(crate) fn change(
    settings: &Settings,
    row: &SettingsRow,
    step: isize,
) -> Option<SettingsChange> {
    Some(match row {
        SettingsRow::Language => {
            SettingsChange::Language(cycle(&LANGUAGES, settings.language, step))
        }
        SettingsRow::Theme => SettingsChange::Theme(cycle(&THEMES, settings.theme, step)),
        SettingsRow::ScanDepth => SettingsChange::ScanDepth(depth(settings, step)?),
        SettingsRow::Workspace(path) => SettingsChange::AutoFastForward {
            workspace: path.clone(),
            enabled: !enabled(settings, row)?,
        },
        SettingsRow::AutoInstall(kind) => SettingsChange::AutoInstall {
            kind: *kind,
            enabled: !enabled(settings, row)?,
        },
        SettingsRow::AiSource(provider) => SettingsChange::AiSource {
            provider: *provider,
            enabled: !enabled(settings, row)?,
        },
        SettingsRow::Insight(insight) => SettingsChange::OverviewInsight {
            insight: *insight,
            enabled: !enabled(settings, row)?,
        },
        SettingsRow::AddWorkspace => return None,
    })
}

/// The neighbouring scan depth; `None` at the ends.
pub(crate) fn depth(settings: &Settings, step: isize) -> Option<u8> {
    let current = settings.scan.max_depth;
    let next = current.checked_add_signed(i8::try_from(step).ok()?)?;
    // A deeper value from the config may only be lowered.
    (next >= 1 && next <= MAX_SCAN_DEPTH.max(current)).then_some(next)
}

fn cycle<T: Copy + PartialEq>(values: &[T], current: T, step: isize) -> T {
    let index = values.iter().position(|v| *v == current).unwrap_or(0);
    values[crate::model::wrap_step(index, step, values.len())]
}
