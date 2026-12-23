//! What the overview reports: only what deviates, most severe first.

use std::path::Path;

use hud_application::settings::{Billing, OverviewInsight};
use hud_application::usecases::updates::JobState;
use hud_display::overview::{
    self, AiToday, RepoIssue, WindowRole, low_volumes, plan_limits, recent_problems, unpinned,
};
use hud_domain::update::{InstallTarget, VersionBump};
use hud_domain::usage::{PlanWindow, Provider};

use crate::format;
use crate::i18n::{Language, Texts as _};
use crate::model::{Model, Section};
use crate::repos::branch;
use crate::status::{self, Status};

/// Names listed per line before the rest is summed up.
const NAMES: usize = 3;

/// One line of the overview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Notice {
    pub(crate) status: Status,
    pub(crate) title: String,
    pub(crate) detail: String,
    /// Where to look closer.
    pub(crate) section: Option<Section>,
}

/// Everything that deviates, most severe first.
pub(crate) fn notices(model: &Model) -> Vec<Notice> {
    let mut notices = Vec::new();
    repo_notices(model, &mut notices);
    unavailable(model, &mut notices);
    if model.shows(OverviewInsight::Problems) {
        problems(model, &mut notices);
    }
    if model.shows(OverviewInsight::Disk) {
        volumes(model, &mut notices);
    }
    updates(model, &mut notices);
    if model.shows(OverviewInsight::PlanLimits) {
        plan_notices(model, &mut notices);
    }
    // Stable, so lines of the same severity keep the order above.
    notices.sort_by_key(|notice| std::cmp::Reverse(notice.status));
    notices
}

/// `a, b, c und 4 weitere`.
fn listed(names: &[String], language: Language) -> String {
    let shown = names.iter().take(NAMES).cloned().collect::<Vec<_>>();
    let text = shown.join(", ");
    match names.len().saturating_sub(NAMES) {
        0 => text,
        more => format!("{text} {}", language.tc("and-more", more)),
    }
}

fn repo_notices(model: &Model, notices: &mut Vec<Notice>) {
    let language = model.language;
    let unpushed = model.shows(OverviewInsight::Unpushed);
    for (wanted, title) in [
        (RepoIssue::Error, "overview-repos-errors"),
        (RepoIssue::Diverged, "overview-repos-diverged"),
        (RepoIssue::Skipped, "overview-repos-skipped"),
        (RepoIssue::Unpushed, "overview-repos-unpushed"),
        (RepoIssue::Behind, "overview-repos-behind"),
    ] {
        let details: Vec<String> = model
            .repo_reports()
            .filter(|report| RepoIssue::of(&report.state, unpushed) == Some(wanted))
            .map(|report| {
                let name = model.repo_label(&report.repo);
                match wanted {
                    RepoIssue::Diverged => match branch(report) {
                        Some(branch) => format!("{name} ({branch})"),
                        None => name,
                    },
                    RepoIssue::Behind => {
                        let commits = report.status.as_ref().map_or(0, |s| s.behind);
                        format!("{name} ↓{commits}")
                    }
                    RepoIssue::Error | RepoIssue::Skipped | RepoIssue::Unpushed => {
                        format!("{name}: {}", status::repo_text(&report.state, language))
                    }
                }
            })
            .collect();
        if !details.is_empty() {
            notices.push(Notice {
                status: wanted.status(),
                title: language.tc(title, details.len()),
                detail: listed(&details, language),
                section: Some(Section::Workspaces),
            });
        }
    }
}

fn unavailable(model: &Model, notices: &mut Vec<Notice>) {
    let names: Vec<String> = model
        .workspaces
        .iter()
        .filter(|workspace| workspace.repos.is_none())
        .map(|workspace| model.tilde(workspace.workspace.as_path()))
        .collect();
    if !names.is_empty() {
        notices.push(Notice {
            status: Status::Warning,
            title: model
                .language
                .tc("overview-workspaces-unavailable", names.len()),
            detail: listed(&names, model.language),
            section: Some(Section::Workspaces),
        });
    }
}

fn problems(model: &Model, notices: &mut Vec<Notice>) {
    let targets: Vec<String> = recent_problems(&model.actions, model.wall)
        .map(|record| model.tilde(Path::new(&record.target)))
        .collect();
    if !targets.is_empty() {
        notices.push(Notice {
            status: Status::Caution,
            title: model.language.tc("overview-problems", targets.len()),
            detail: listed(&targets, model.language),
            section: Some(Section::Log),
        });
    }
}

fn volumes(model: &Model, notices: &mut Vec<Notice>) {
    for volume in low_volumes(&model.volumes, &model.workspaces) {
        let free = format::gigabytes(volume.available, model.language);
        notices.push(Notice {
            status: Status::Caution,
            title: model.language.t("overview-disk"),
            detail: model.language.ta(
                "overview-disk-low",
                &[("name", &volume.name), ("free", &free)],
            ),
            section: None,
        });
    }
}

/// Message id of a source's name.
pub(crate) fn source_name(source: hud_domain::update::SourceId) -> &'static str {
    match source {
        hud_domain::update::SourceId::Homebrew => "src-homebrew",
        hud_domain::update::SourceId::Npm => "src-npm",
        hud_domain::update::SourceId::Skills => "src-skills",
    }
}

/// Updates that can be installed; pinned packages do not count.
pub(crate) fn update_count(model: &Model) -> usize {
    unpinned(&model.updates).count()
}

fn updates(model: &Model, notices: &mut Vec<Notice>) {
    let total = update_count(model);
    if total == 0 {
        return;
    }
    let language = model.language;
    let count_of = |source| {
        unpinned(&model.updates)
            .filter(|(from, _)| *from == source)
            .count()
    };
    let mut parts: Vec<String> = model
        .updates
        .iter()
        .map(|report| (report.source, count_of(report.source)))
        .filter(|(_, count)| *count > 0)
        .map(|(source, count)| format!("{} {count}", language.t(source_name(source))))
        .collect();
    if model.shows(OverviewInsight::UpdateAttention) {
        let candidates = || unpinned(&model.updates).map(|(_, candidate)| candidate);
        let major = candidates()
            .filter(|candidate| candidate.bump() == VersionBump::Major)
            .count();
        let password = candidates()
            .filter(|candidate| {
                model
                    .job_for(&InstallTarget::Package((*candidate).clone()))
                    .is_some_and(|job| job.state == JobState::NeedsInteraction)
            })
            .count();
        for (key, count) in [
            ("overview-updates-major", major),
            ("overview-updates-password", password),
        ] {
            if count > 0 {
                parts.push(language.tc(key, count));
            }
        }
    }
    notices.push(Notice {
        status: Status::Advisory,
        title: language.tc("overview-updates", total),
        detail: parts.join(", "),
        section: Some(Section::Updates),
    });
}

/// Message id of a provider's name.
pub(crate) fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => "ai-claude",
        Provider::Codex => "ai-codex",
    }
}

/// `5 Stunden`, `7 Tage`; without a length the window's role.
pub(crate) fn window_name(language: Language, window: &PlanWindow, fallback: &str) -> String {
    let count = |minutes: u32| usize::try_from(minutes).unwrap_or(usize::MAX);
    match window.minutes {
        Some(minutes) if minutes > 0 && minutes % 1440 == 0 => {
            language.tc("plan-window-days", count(minutes / 1440))
        }
        Some(minutes) if minutes > 0 && minutes % 60 == 0 => {
            language.tc("plan-window-hours", count(minutes / 60))
        }
        Some(minutes) if minutes > 0 => language.tc("plan-window-minutes", count(minutes)),
        Some(_) | None => language.t(fallback),
    }
}

/// Message id of a window whose length is unknown.
pub(crate) fn role_name(role: WindowRole) -> &'static str {
    match role {
        WindowRole::Primary => "plan-window-primary",
        WindowRole::Secondary => "plan-window-secondary",
    }
}

/// Subscription windows that still run and are almost used up.
fn plan_notices(model: &Model, notices: &mut Vec<Notice>) {
    let Some(usage) = &model.usage else { return };
    let language = model.language;
    for limit in plan_limits(usage, model.wall) {
        let source = language.t(provider_name(limit.provider));
        let percent = format::percent(limit.used_permille);
        let window = window_name(language, &limit.window, role_name(limit.role));
        let time = format::clock(
            limit.window.resets_at,
            model.wall,
            &model.environment.time_zone,
            language,
        );
        notices.push(Notice {
            status: limit.status,
            title: language.ta(
                "overview-plan-limit",
                &[("source", &source), ("percent", &percent)],
            ),
            detail: language.ta(
                "overview-plan-detail",
                &[("window", &window), ("time", &time)],
            ),
            section: Some(Section::Ai),
        });
    }
}

pub(crate) fn ai_today(model: &Model) -> Option<AiToday> {
    let usage = model.usage.as_ref()?;
    overview::ai_today(usage, |provider| billing(model, provider))
}

pub(crate) fn billing(model: &Model, provider: Provider) -> Billing {
    match provider {
        Provider::Claude => model.preferences.claude.billing,
        Provider::Codex => model.preferences.codex.billing,
    }
}

/// Message id of what a cost figure means.
pub(crate) fn billing_name(billing: Billing) -> &'static str {
    match billing {
        Billing::Subscription => "ai-api-equivalent",
        Billing::Api => "ai-estimate",
    }
}

/// `Letzte Prüfung vor 4 min`, or that the first one is still running.
pub(crate) fn last_check(model: &Model) -> String {
    let language = model.language;
    match model.last_sync {
        Some(at) => {
            let ago = format::ago(model.seconds_since(at), language);
            language.ta("overview-last-check", &[("ago", &ago)])
        }
        None if model.syncing || model.scan.is_some() => language.t("overview-checking"),
        None => String::new(),
    }
}
