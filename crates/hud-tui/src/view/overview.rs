//! Overview: machine load with sparklines, then only what deviates (Dark Cockpit).

use hud_application::ports::system::SystemSample;
use hud_application::settings::{Billing, OverviewInsight};
use hud_application::usecases::updates::JobState;
use hud_display::format;
use hud_display::overview::{
    RepoIssue, WindowRole, low_volumes, plan_limits, recent_problems, unpinned,
};
use hud_domain::update::{InstallTarget, SourceId, VersionBump};
use hud_domain::usage::Provider;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::ai_kpis;
use crate::Model;
use crate::i18n::{t, t_args, t_count};
use crate::icons::{Source, Status, source_glyph, status_glyph};
use crate::theme::Activity;

const LABEL_WIDTH: usize = 12;
/// One block per sample: 60 samples every 2 s are the last two minutes.
pub(crate) const SPARK_SAMPLES: usize = 60;
const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
/// From here on a load value is shown in `caution`.
const HIGH_LOAD: u8 = 90;

pub(super) fn render(model: &Model, frame: &mut Frame, area: Rect) {
    let lines = lines(model, area.width);
    super::render_scrolled(model, frame, area, lines, model.overview_scroll);
}

/// Everything the overview shows, top to bottom, for an area `width` wide.
pub(super) fn lines<'a>(model: &Model, width: u16) -> Vec<Line<'a>> {
    let mut lines = system_lines(model, width);
    lines.push(Line::raw(""));
    let deviations = deviation_lines(model);
    if deviations.is_empty() {
        lines.push(calm_line(model));
    } else {
        lines.extend(deviations);
    }
    if let Some(line) = ai_today(model) {
        lines.push(Line::raw(""));
        lines.push(line);
    }
    let width = usize::from(width);
    let calendars = [
        model
            .usage
            .as_ref()
            .map(|report| (Activity::Ai, &report.calendar)),
        model
            .git_activity
            .as_ref()
            .map(|calendar| (Activity::Git, calendar)),
    ];
    for (activity, calendar) in calendars.into_iter().flatten() {
        let calendar = super::calendar::lines(model, activity, calendar, width);
        if !calendar.is_empty() {
            lines.push(Line::raw(""));
            lines.extend(calendar);
        }
    }
    lines
}

fn system_lines<'a>(model: &Model, width: u16) -> Vec<Line<'a>> {
    // Label, value and the memory figures take about 42 columns.
    let cells = usize::from(width)
        .saturating_sub(42)
        .clamp(10, SPARK_SAMPLES);
    let language = model.settings.language;
    let theme = &model.theme;
    // With Nerd Font icons each value gets its symbol in front of the name.
    let label = |key: &str, source: Source| {
        let name = t(language, key);
        let text = source_glyph(model.settings.icons, source)
            .map_or_else(|| name.clone(), |glyph| format!("{glyph} {name}"));
        Span::styled(fit(&text, LABEL_WIDTH), Style::new().fg(theme.soft))
    };
    let Some(latest) = model.load.back().copied() else {
        return vec![Line::styled(
            t(language, "overview-measuring"),
            Style::new().fg(theme.soft),
        )];
    };
    let load = |percent: u8| {
        let color = if percent >= HIGH_LOAD {
            theme.status(Status::Caution)
        } else {
            theme.ink
        };
        Span::styled(format!("{percent:>3} %   "), Style::new().fg(color))
    };
    let spark =
        |values: Vec<u8>| Span::styled(sparkline(&values, cells), Style::new().fg(theme.muted));
    let cpu: Vec<u8> = model.load.iter().map(|s| s.cpu_percent).collect();
    let memory: Vec<u8> = model
        .load
        .iter()
        .map(SystemSample::memory_percent)
        .collect();
    vec![
        Line::from(vec![
            label("overview-cpu", Source::Cpu),
            load(latest.cpu_percent),
            spark(cpu),
        ]),
        Line::from(vec![
            label("overview-memory", Source::Memory),
            load(latest.memory_percent()),
            spark(memory),
            Span::styled(
                format!(
                    "   {} / {}",
                    format::gigabytes(latest.memory_used, language),
                    format::gigabytes(latest.memory_total, language)
                ),
                Style::new().fg(theme.muted),
            ),
        ]),
        Line::from(vec![
            label("overview-processes", Source::Processes),
            Span::styled(latest.processes.to_string(), Style::new().fg(theme.ink)),
        ]),
    ]
}

/// Repositories and updates that need attention, one line per area.
fn deviation_lines<'a>(model: &Model) -> Vec<Line<'a>> {
    let mut lines = Vec::new();
    let repos = repo_counts(model);
    let parts: Vec<(Status, String)> = [
        (Status::Advisory, "overview-repos-behind", repos.behind),
        (Status::Caution, "overview-repos-unpushed", repos.unpushed),
        (Status::Caution, "overview-repos-skipped", repos.skipped),
        (Status::Warning, "overview-repos-diverged", repos.diverged),
        (Status::Warning, "overview-repos-errors", repos.errors),
        (
            Status::Warning,
            "overview-workspaces-unavailable",
            repos.unavailable,
        ),
    ]
    .into_iter()
    .filter(|(_, _, count)| *count > 0)
    .map(|(status, key, count)| {
        (
            status,
            t_count(model.settings.language, key, "count", count),
        )
    })
    .collect();
    if !parts.is_empty() {
        lines.push(status_line(model, parts));
    }
    if let Some(line) = updates_line(model) {
        lines.push(line);
    }
    let problems = problems(model);
    if problems > 0 && shows(model, OverviewInsight::Problems) {
        let text = t_count(
            model.settings.language,
            "overview-problems",
            "count",
            problems,
        );
        lines.push(status_line(model, vec![(Status::Caution, text)]));
    }
    if shows(model, OverviewInsight::PlanLimits) {
        lines.extend(plan_lines(model));
    }
    if shows(model, OverviewInsight::Disk) {
        lines.extend(volume_lines(model));
    }
    lines
}

/// One line per volume that runs out of space.
fn volume_lines<'a>(model: &Model) -> Vec<Line<'a>> {
    let language = model.settings.language;
    low_volumes(&model.volumes, &model.workspaces)
        .into_iter()
        .map(|volume| {
            let free = format::gigabytes(volume.available, language);
            let text = t_args(
                language,
                "overview-disk-low",
                &[("name", &volume.name), ("free", &free)],
            );
            status_line(model, vec![(Status::Caution, text)])
        })
        .collect()
}

/// One line per subscription window that is almost used up.
fn plan_lines<'a>(model: &Model) -> Vec<Line<'a>> {
    let language = model.settings.language;
    let Some(usage) = model.usage.as_ref() else {
        return Vec::new();
    };
    let now = model.wall.unwrap_or(usage.at);
    plan_limits(usage, now)
        .into_iter()
        .map(|limit| {
            let source = match limit.provider {
                Provider::Claude => "ai-claude",
                Provider::Codex => "ai-codex",
            };
            let fallback = match limit.role {
                WindowRole::Primary => "plan-window-primary",
                WindowRole::Secondary => "plan-window-secondary",
            };
            let text = t_args(
                language,
                "overview-plan-limit",
                &[
                    ("source", &t(language, source)),
                    (
                        "window",
                        &ai_kpis::window_name(language, &limit.window, fallback),
                    ),
                    ("percent", &format::percent(limit.used_permille)),
                    ("time", &ai_kpis::clock(model, limit.window.resets_at, now)),
                ],
            );
            status_line(model, vec![(limit.status, text)])
        })
        .collect()
}

/// Logged actions that ended without success in the last 24 hours, as the
/// log's problems filter shows them, but without those still running.
fn problems(model: &Model) -> u32 {
    let Some(wall) = model.wall else {
        return 0;
    };
    let count = recent_problems(&model.actions, wall).count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[derive(Default)]
struct RepoCounts {
    behind: u32,
    unpushed: u32,
    skipped: u32,
    diverged: u32,
    errors: u32,
    unavailable: u32,
}

fn repo_counts(model: &Model) -> RepoCounts {
    let mut counts = RepoCounts::default();
    let unpushed = shows(model, OverviewInsight::Unpushed);
    for workspace in &model.workspaces {
        if workspace.repos.is_none() {
            counts.unavailable += 1;
        }
    }
    for repo in model.repo_rows() {
        match RepoIssue::of(&repo.state, unpushed) {
            None => {}
            Some(RepoIssue::Behind) => counts.behind += 1,
            Some(RepoIssue::Diverged) => counts.diverged += 1,
            Some(RepoIssue::Unpushed) => counts.unpushed += 1,
            Some(RepoIssue::Skipped) => counts.skipped += 1,
            Some(RepoIssue::Error) => counts.errors += 1,
        }
    }
    counts
}

/// `◆ 11 Updates (Homebrew 1, npm 10)`; pinned packages do not count.
fn updates_line<'a>(model: &Model) -> Option<Line<'a>> {
    let language = model.settings.language;
    let per_source: Vec<(SourceId, u32)> = model
        .updates
        .iter()
        .filter_map(|report| {
            let count = unpinned(&model.updates)
                .filter(|(source, _)| *source == report.source)
                .count();
            (count > 0).then(|| (report.source, u32::try_from(count).unwrap_or(u32::MAX)))
        })
        .collect();
    let total: u32 = per_source.iter().map(|(_, count)| count).sum();
    if total == 0 {
        return None;
    }
    let sources = per_source
        .iter()
        .map(|(source, count)| {
            let name = t(
                language,
                match source {
                    SourceId::Homebrew => "src-homebrew",
                    SourceId::Npm => "src-npm",
                    SourceId::Skills => "src-skills",
                },
            );
            format!("{name} {count}")
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut text = format!(
        "{} ({sources})",
        t_count(language, "overview-updates", "count", total)
    );
    if shows(model, OverviewInsight::UpdateAttention) {
        let (major, password) = attention(model);
        for (key, count) in [
            ("overview-updates-major", major),
            ("overview-updates-password", password),
        ] {
            if count > 0 {
                text.push_str(", ");
                text.push_str(&t_count(language, key, "count", count));
            }
        }
    }
    Some(status_line(model, vec![(Status::Advisory, text)]))
}

/// Unpinned updates across a major version, and those whose last
/// installation in this session asked for a password, as the Updates tab marks them.
fn attention(model: &Model) -> (u32, u32) {
    let (mut major, mut password) = (0, 0);
    for (_, candidate) in unpinned(&model.updates) {
        if candidate.bump() == VersionBump::Major {
            major += 1;
        }
        let target = InstallTarget::Package(candidate.clone());
        if model
            .job_for(&target)
            .is_some_and(|job| job.state == JobState::NeedsInteraction)
        {
            password += 1;
        }
    }
    (major, password)
}

/// Before the settings are loaded every addition counts as switched on.
fn shows(model: &Model, insight: OverviewInsight) -> bool {
    model
        .preferences
        .as_ref()
        .is_none_or(|preferences| preferences.overview.shows(insight))
}

fn status_line<'a>(model: &Model, parts: Vec<(Status, String)>) -> Line<'a> {
    let mut spans = Vec::with_capacity(parts.len());
    for (index, (status, text)) in parts.into_iter().enumerate() {
        let gap = if index == 0 { "" } else { "   " };
        spans.push(Span::styled(
            format!("{gap}{} {text}", status_glyph(model.settings.icons, status)),
            Style::new().fg(model.theme.status(status)),
        ));
    }
    Line::from(spans)
}

/// The single neutral sentence of the normal state.
fn calm_line<'a>(model: &Model) -> Line<'a> {
    let language = model.settings.language;
    let text = match (model.last_sync, model.now) {
        (Some(at), Some(now)) => {
            let minutes = now.duration_since(at).as_secs() / 60;
            if minutes == 0 {
                t(language, "overview-calm-now")
            } else {
                t_args(
                    language,
                    "overview-calm-since",
                    &[("minutes", &minutes.to_string())],
                )
            }
        }
        _ if model.workspaces.is_empty() && model.updates.is_empty() => {
            t(language, "overview-checking")
        }
        _ => t(language, "overview-calm"),
    };
    Line::styled(text, Style::new().fg(model.theme.soft))
}

/// `KI heute  1,2 M Token  ≈ 4,10 $ API-Äquivalent`, all sources together.
fn ai_today<'a>(model: &Model) -> Option<Line<'a>> {
    let language = model.settings.language;
    let theme = &model.theme;
    let today = hud_display::overview::ai_today(model.usage.as_ref()?, |provider| {
        model
            .preferences
            .as_ref()
            .map_or(Billing::Subscription, |preferences| match provider {
                Provider::Claude => preferences.claude.billing,
                Provider::Codex => preferences.codex.billing,
            })
    })?;
    let basis = t(
        language,
        match today.billing {
            Billing::Subscription => "ai-api-equivalent",
            Billing::Api => "ai-estimate",
        },
    );
    Some(Line::from(vec![
        Span::styled(
            fit(&t(language, "overview-ai-today"), LABEL_WIDTH),
            Style::new().fg(theme.soft),
        ),
        Span::styled(
            format!(
                "{} {}   ≈ {}",
                format::compact(today.tokens, language),
                t(language, "ai-tokens"),
                format::money(today.cost, language)
            ),
            Style::new().fg(theme.ink).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("   {basis}"), Style::new().fg(theme.soft)),
    ]))
}

/// Right-aligned so the newest value is always at the same place; a narrow
/// window shows only the most recent `cells` samples.
pub(crate) fn sparkline(values: &[u8], cells: usize) -> String {
    let cells = cells.min(SPARK_SAMPLES);
    let recent = &values[values.len().saturating_sub(cells)..];
    let mut line = " ".repeat(cells - recent.len());
    for &value in recent {
        let index = usize::from(value.min(100)) * (BLOCKS.len() - 1) / 100;
        line.push(BLOCKS[index]);
    }
    line
}

fn fit(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count < width {
        format!("{text}{}", " ".repeat(width - count))
    } else {
        let mut cut: String = text.chars().take(width.saturating_sub(2)).collect();
        cut.push_str("… ");
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparkline_is_right_aligned_and_scaled() {
        let line = sparkline(&[0, 50, 100], SPARK_SAMPLES);
        assert_eq!(line.chars().count(), SPARK_SAMPLES);
        assert!(line.ends_with("▁▄█"), "{line:?}");
    }

    #[test]
    fn sparkline_keeps_only_the_last_two_minutes() {
        let values = vec![100; SPARK_SAMPLES + 10];
        assert_eq!(sparkline(&values, SPARK_SAMPLES), "█".repeat(SPARK_SAMPLES));
    }

    fn system_labels(icons: crate::settings::IconSet) -> Vec<String> {
        use hud_application::AppEvent;
        let mut model = Model::new(crate::UiSettings {
            icons,
            ..crate::UiSettings::default()
        });
        crate::update(
            &mut model,
            crate::Msg::App(AppEvent::System(SystemSample {
                cpu_percent: 20,
                memory_used: 1,
                memory_total: 2,
                processes: 3,
            })),
        );
        system_lines(&model, 115)
            .iter()
            .map(|line| line.spans[0].content.trim_end().to_owned())
            .collect()
    }

    #[test]
    fn nerd_icons_mark_cpu_memory_and_processes() {
        assert_eq!(
            system_labels(crate::settings::IconSet::Nerd),
            vec!["\u{f4bc} CPU", "\u{f035b} Memory", "\u{f0ae} Processes"]
        );
    }

    #[test]
    fn other_sets_show_only_the_names() {
        assert_eq!(
            system_labels(crate::settings::IconSet::Unicode),
            vec!["CPU", "Memory", "Processes"]
        );
    }
}
