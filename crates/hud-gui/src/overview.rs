//! What the overview reports: only what deviates, most severe first.

use std::path::Path;

use hud_application::ports::system::Volume;
use hud_application::ports::updates::SourceCheck;
use hud_application::settings::{Billing, OverviewInsight};
use hud_application::usecases::updates::JobState;
use hud_application::usecases::workspaces::{RepoReport, RepoState};
use hud_domain::action::{ActionRecord, Outcome};
use hud_domain::git::SkipReason;
use hud_domain::update::{InstallTarget, UpdateCandidate, VersionBump};
use hud_domain::usage::{CostEstimate, PRICES_AS_OF, Period, PlanWindow, Provider};
use jiff::SignedDuration;

use crate::format;
use crate::i18n::Language;
use crate::model::{Model, Section};
use crate::repos::branch;
use crate::status::{self, Status};

/// How far back problems from the log count.
const PROBLEM_WINDOW: SignedDuration = SignedDuration::from_hours(24);
/// Below this share of free space, in percent, a volume is reported.
const LOW_SPACE: u8 = 10;
/// From this share of a subscription window on, in per mille, it is reported.
const PLAN_ATTENTION: u16 = 800;
/// From this share on it is a caution.
pub(crate) const PLAN_CAUTION: u16 = 900;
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
        plan_limits(model, &mut notices);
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

/// Which line a repository belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Error,
    Diverged,
    Skipped,
    Unpushed,
    Behind,
}

fn repo_notices(model: &Model, notices: &mut Vec<Notice>) {
    let language = model.language;
    let unpushed = model.shows(OverviewInsight::Unpushed);
    let kind = |report: &RepoReport| match &report.state {
        RepoState::UpToDate | RepoState::FastForwarded(_) => None,
        // Opted out means behind and waiting for a manual fast-forward.
        RepoState::Behind(_) | RepoState::Skipped(SkipReason::OptedOut) => Some(Kind::Behind),
        RepoState::Skipped(SkipReason::Diverged { .. }) => Some(Kind::Diverged),
        RepoState::Skipped(SkipReason::Ahead(_)) if unpushed => Some(Kind::Unpushed),
        RepoState::Skipped(_) => Some(Kind::Skipped),
        RepoState::Error(_) => Some(Kind::Error),
    };
    for (wanted, status, title) in [
        (Kind::Error, Status::Warning, "overview-repos-errors"),
        (Kind::Diverged, Status::Warning, "overview-repos-diverged"),
        (Kind::Skipped, Status::Caution, "overview-repos-skipped"),
        (Kind::Unpushed, Status::Caution, "overview-repos-unpushed"),
        (Kind::Behind, Status::Advisory, "overview-repos-behind"),
    ] {
        let details: Vec<String> = model
            .repo_reports()
            .filter(|report| kind(report) == Some(wanted))
            .map(|report| {
                let name = model.repo_label(&report.repo);
                match wanted {
                    Kind::Diverged => match branch(report) {
                        Some(branch) => format!("{name} ({branch})"),
                        None => name,
                    },
                    Kind::Behind => {
                        let commits = report.status.as_ref().map_or(0, |s| s.behind);
                        format!("{name} ↓{commits}")
                    }
                    Kind::Error | Kind::Skipped | Kind::Unpushed => {
                        format!("{name}: {}", status::repo_text(&report.state, language))
                    }
                }
            })
            .collect();
        if !details.is_empty() {
            notices.push(Notice {
                status,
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

/// Logged actions that ended without success in the last 24 hours, as the
/// log's problems filter shows them, but without those still running.
pub(crate) fn recent_problems(model: &Model) -> Vec<&ActionRecord> {
    let since = model.wall - PROBLEM_WINDOW;
    model
        .actions
        .iter()
        .filter(|record| {
            let failed = record
                .outcome
                .as_ref()
                .is_some_and(|outcome| *outcome != Outcome::Succeeded);
            failed && record.finished_at.unwrap_or(record.started_at) >= since
        })
        .collect()
}

fn problems(model: &Model, notices: &mut Vec<Notice>) {
    let targets: Vec<String> = recent_problems(model)
        .iter()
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

/// Volumes that hold the system or a workspace and run out of space.
fn volumes(model: &Model, notices: &mut Vec<Notice>) {
    let paths = std::iter::once(Path::new("/")).chain(
        model
            .workspaces
            .iter()
            .map(|report| report.workspace.as_path()),
    );
    let mut seen: Vec<&Path> = Vec::new();
    for path in paths {
        let Some(volume) = Volume::holding(&model.volumes, path) else {
            continue;
        };
        if seen.contains(&volume.mount.as_path()) {
            continue;
        }
        seen.push(&volume.mount);
        let low =
            u128::from(volume.available) * 100 < u128::from(volume.total) * u128::from(LOW_SPACE);
        if low {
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
}

/// Message id of a source's name.
pub(crate) fn source_name(source: hud_domain::update::SourceId) -> &'static str {
    match source {
        hud_domain::update::SourceId::Homebrew => "src-homebrew",
        hud_domain::update::SourceId::Npm => "src-npm",
        hud_domain::update::SourceId::Skills => "src-skills",
    }
}

fn unpinned(check: &SourceCheck) -> impl Iterator<Item = &UpdateCandidate> {
    check.candidates.iter().filter(|c| !c.pinned)
}

/// Updates that can be installed; pinned packages do not count.
pub(crate) fn update_count(model: &Model) -> usize {
    model
        .updates
        .iter()
        .filter_map(|report| report.check.as_ref()?.as_ref().ok())
        .map(|check| unpinned(check).count())
        .sum()
}

fn updates(model: &Model, notices: &mut Vec<Notice>) {
    let total = update_count(model);
    if total == 0 {
        return;
    }
    let language = model.language;
    let checks = || {
        model.updates.iter().filter_map(|report| {
            let check = report.check.as_ref()?.as_ref().ok()?;
            Some((report.source, check))
        })
    };
    let mut parts: Vec<String> = checks()
        .map(|(source, check)| (source, unpinned(check).count()))
        .filter(|(_, count)| *count > 0)
        .map(|(source, count)| format!("{} {count}", language.t(source_name(source))))
        .collect();
    if model.shows(OverviewInsight::UpdateAttention) {
        let candidates = || checks().flat_map(|(_, check)| unpinned(check));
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

/// Subscription windows that still run and are almost used up.
fn plan_limits(model: &Model, notices: &mut Vec<Notice>) {
    let Some(report) = &model.usage else { return };
    let language = model.language;
    for source in &report.sources {
        let Some(plan) = &source.plan else { continue };
        let name = language.t(provider_name(source.state.provider));
        for (window, fallback) in [
            (plan.primary, "plan-window-primary"),
            (plan.secondary, "plan-window-secondary"),
        ] {
            let Some(window) =
                window.filter(|w| w.is_current(model.wall) && w.used_permille >= PLAN_ATTENTION)
            else {
                continue;
            };
            let used = window.used_permille.min(1000);
            let time = format::clock(
                window.resets_at,
                model.wall,
                &model.environment.time_zone,
                language,
            );
            notices.push(Notice {
                status: if used >= PLAN_CAUTION {
                    Status::Caution
                } else {
                    Status::Advisory
                },
                title: language.ta(
                    "overview-plan-limit",
                    &[("source", &name), ("percent", &format::percent(used))],
                ),
                detail: language.ta(
                    "overview-plan-detail",
                    &[
                        ("window", &window_name(language, &window, fallback)),
                        ("time", &time),
                    ],
                ),
                section: Some(Section::Ai),
            });
        }
    }
}

/// Tokens and cost of today, all sources together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AiToday {
    pub(crate) tokens: u64,
    pub(crate) cost: CostEstimate,
    /// Names of the sources.
    pub(crate) sources: Vec<Provider>,
    /// Only a pure API setup pays what the estimate says.
    pub(crate) billing: Billing,
}

pub(crate) fn ai_today(model: &Model) -> Option<AiToday> {
    let report = model.usage.as_ref()?;
    let today: Vec<_> = report
        .sources
        .iter()
        .filter_map(|source| Some((source.state.provider, source.period(Period::Today)?)))
        .collect();
    if today.is_empty() {
        return None;
    }
    let api = today
        .iter()
        .all(|(provider, _)| billing(model, *provider) == Billing::Api);
    Some(AiToday {
        tokens: today.iter().map(|(_, u)| u.tokens.value.total()).sum(),
        cost: CostEstimate {
            micro_usd: today.iter().map(|(_, u)| u.cost.value.micro_usd).sum(),
            prices_as_of: PRICES_AS_OF,
        },
        sources: today.iter().map(|(provider, _)| *provider).collect(),
        billing: if api {
            Billing::Api
        } else {
            Billing::Subscription
        },
    })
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
