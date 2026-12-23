//! Sidebar, footer and the frame around the open section.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Hsla, Role, WindowControlArea, div, px};
use hud_application::usecases::updates::JobState;
use hud_application::usecases::workspaces::RepoState;

use super::widgets::{DISPLAY, Kind, bars, icon_svg};
use super::{Ui, ai, dialogs, log, overview, settings, updates, workspaces};
use crate::format;
use crate::model::{Model, Section};
use crate::overview::update_count;
use crate::repos;
use crate::status::{self, Status};
use crate::update::Msg;

/// Sidebar width; below [`NARROW`] it shrinks to [`RAIL`].
pub(crate) const SIDEBAR: f32 = 240.;
pub(crate) const RAIL: f32 = 72.;
/// Window width below which the sidebar only shows icons.
pub(crate) const NARROW: f32 = 960.;
/// From here on a load value is shown in `caution`.
const HIGH_LOAD: u8 = 90;
/// Room for the window buttons of macOS.
const TITLEBAR: f32 = 44.;

/// The whole main window.
pub(crate) fn window(ui: &Ui<'_>) -> Div {
    let palette = ui.palette;
    let section: AnyElement = match ui.model.section {
        Section::Overview => overview::view(ui).into_any_element(),
        Section::Workspaces => workspaces::view(ui).into_any_element(),
        Section::Updates => updates::view(ui).into_any_element(),
        Section::Ai => ai::view(ui).into_any_element(),
        Section::Log => log::view(ui).into_any_element(),
        Section::Settings => settings::view(ui).into_any_element(),
    };
    let padding = if ui.narrow { 20. } else { 28. };
    div()
        .relative()
        .size_full()
        .flex()
        .bg(palette.panel)
        .child(if ui.narrow { rail(ui) } else { sidebar(ui) })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_none()
                        .h(px(14.))
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .px(px(padding))
                        .flex()
                        .flex_col()
                        .gap(px(18.))
                        .child(section),
                )
                .children(footer(ui)),
        )
        .children(dialogs::view(ui))
}

/// Open messages per section, most severe first.
fn badges(model: &Model, section: Section) -> Vec<(Status, usize)> {
    match section {
        Section::Workspaces => {
            let mut counts = repos::deviations(model, model.repo_reports());
            let missing = model
                .workspaces
                .iter()
                .filter(|workspace| workspace.repos.is_none())
                .count();
            match counts.first_mut() {
                Some((Status::Warning, count)) => *count += missing,
                _ if missing > 0 => counts.insert(0, (Status::Warning, missing)),
                _ => {}
            }
            counts
        }
        Section::Updates => match update_count(model) {
            0 => Vec::new(),
            count => vec![(Status::Advisory, count)],
        },
        Section::Log => {
            match hud_display::overview::recent_problems(&model.actions, model.wall).count() {
                0 => Vec::new(),
                count => vec![(Status::Caution, count)],
            }
        }
        Section::Overview | Section::Ai | Section::Settings => Vec::new(),
    }
}

fn icon(section: Section) -> &'static str {
    match section {
        Section::Overview => "overview",
        Section::Workspaces => "workspaces",
        Section::Updates => "updates",
        Section::Ai => "ai",
        Section::Log => "log",
        Section::Settings => "settings",
    }
}

/// `Workspaces, 2, 3, 1` for assistive technology.
fn nav_label(ui: &Ui<'_>, section: Section, badges: &[(Status, usize)]) -> String {
    let counts = badges.iter().map(|(_, count)| count.to_string());
    std::iter::once(ui.t(section.title()))
        .chain(counts)
        .collect::<Vec<_>>()
        .join(", ")
}

fn sidebar(ui: &Ui<'_>) -> Div {
    let palette = ui.palette;
    let items = Section::ALL.map(|section| {
        let active = section == ui.model.section;
        let badges = badges(ui.model, section);
        let color = if active { palette.focus } else { palette.muted };
        div()
            .id(section.title())
            .role(Role::Tab)
            .aria_label(nav_label(ui, section, &badges))
            .aria_selected(active)
            .flex_none()
            .h(px(36.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .map(|item| {
                if active {
                    item.bg(palette.tint)
                        .text_color(palette.focus)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    item.text_color(palette.ink)
                        .hover(move |style| style.bg(palette.raised))
                }
            })
            .child(icon_svg(icon(section), 18., color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(ui.t(section.title())),
            )
            .children(badges.into_iter().map(|(status, count)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.status(status))
                    .child(ui.symbol(status, 9.))
                    .child(count.to_string())
            }))
            .on_click(ui.send(Msg::Open(section)))
    });
    div()
        .flex_none()
        .w(px(SIDEBAR))
        .h_full()
        .px(px(12.))
        .pb(px(16.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .bg(palette.side)
        .border_r_1()
        .border_color(palette.line)
        .child(
            div()
                .flex_none()
                .h(px(TITLEBAR))
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            div()
                .id("sections")
                .role(Role::TabList)
                .flex()
                .flex_col()
                .gap(px(3.))
                .children(items),
        )
        .child(div().flex_1())
        .child(instruments(ui))
}

fn instruments(ui: &Ui<'_>) -> Div {
    let palette = ui.palette;
    let load = &ui.model.load;
    let latest = load.back();
    // Missing samples stay empty on the left, so the newest is always right.
    let history = |value: fn(&hud_application::ports::system::SystemSample) -> u8| {
        let missing = crate::model::LOAD_SAMPLES.saturating_sub(load.len());
        std::iter::repeat_n(0, missing)
            .chain(load.iter().map(|sample| u64::from(value(sample))))
            .collect::<Vec<u64>>()
    };
    div()
        .flex_none()
        .pt(px(14.))
        .px(px(10.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .border_t_1()
        .border_color(palette.line)
        .child(gauge(
            ui,
            "load-cpu",
            String::new(),
            latest.map(|s| s.cpu_percent),
            &history(|s| s.cpu_percent),
        ))
        .child(gauge(
            ui,
            "load-memory",
            latest.map_or_default(|s| {
                format!(
                    "{} / {}",
                    format::gigabytes(s.memory_used, ui.language).trim_end_matches(" GB"),
                    format::gigabytes(s.memory_total, ui.language)
                )
            }),
            latest.map(hud_application::ports::system::SystemSample::memory_percent),
            &history(hud_application::ports::system::SystemSample::memory_percent),
        ))
        .child(
            div()
                .flex()
                .text_size(px(12.))
                .text_color(palette.soft)
                .child(div().flex_1().child(ui.t("load-processes")))
                .children(latest.map(|s| {
                    div()
                        .text_color(palette.ink)
                        .child(format::count(u64::from(s.processes), ui.language))
                })),
        )
        .child(version(ui))
}

fn version(ui: &Ui<'_>) -> Div {
    let palette = ui.palette;
    div()
        .flex()
        .items_center()
        .text_size(px(12.))
        .text_color(palette.soft)
        .child(div().flex_1().map(|line| {
            match &ui.model.installed {
                // After an update the running version is the old one.
                Some(installed) => line
                    .text_color(palette.status(Status::Advisory))
                    .child(ui.ta("version-restart", &[("installed", installed.as_str())])),
                None => line.child(format!("hud {}", ui.model.environment.version)),
            }
        }))
        .child(
            div()
                .id("show-keys")
                .role(Role::Button)
                .aria_label(ui.t("help-title"))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .text_color(palette.muted)
                .hover(move |style| style.text_color(palette.ink))
                .child(ui.t("help-title"))
                .child(ui.key_hint("?", false))
                .on_click(ui.send(Msg::ShowHelp)),
        )
}

/// `caution` for a high load, else `normal`.
fn load_color(ui: &Ui<'_>, percent: Option<u8>, normal: Hsla) -> Hsla {
    match percent {
        Some(percent) if percent >= HIGH_LOAD => ui.palette.status(Status::Caution),
        Some(_) | None => normal,
    }
}

/// Name, value and the last two minutes of a load.
fn gauge(ui: &Ui<'_>, label: &str, note: String, percent: Option<u8>, history: &[u64]) -> Div {
    let palette = ui.palette;
    let value = percent.map_or_else(|| ui.t("measuring"), |percent| format!("{percent} %"));
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(palette.soft)
                .child(div().flex_1().child(ui.t(label)))
                .child(note)
                .child(
                    div()
                        .font_family(DISPLAY)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(16.))
                        .text_color(load_color(ui, percent, palette.ink))
                        .child(value),
                ),
        )
        .child(bars(history, 100, 22., palette.soft, 0.7))
}

fn rail(ui: &Ui<'_>) -> Div {
    let palette = ui.palette;
    let items = Section::ALL.map(|section| {
        let active = section == ui.model.section;
        let badges = badges(ui.model, section);
        let color = if active { palette.focus } else { palette.muted };
        div()
            .id(section.title())
            .role(Role::Tab)
            .aria_label(nav_label(ui, section, &badges))
            .aria_selected(active)
            .relative()
            .flex_none()
            .size(px(44.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .cursor_pointer()
            .map(|item| {
                if active {
                    item.bg(palette.tint)
                } else {
                    item.hover(move |style| style.bg(palette.raised))
                }
            })
            .child(icon_svg(icon(section), 18., color))
            .children(badges.first().map(|(status, _)| {
                div()
                    .absolute()
                    .top(px(4.))
                    .right(px(4.))
                    .child(ui.symbol(*status, 10.))
            }))
            .on_click(ui.send(Msg::Open(section)))
    });
    let value = |label: &str, value: Option<u8>| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .child(ui.t(label))
            .text_color(load_color(ui, value, palette.muted))
            .children(value.map(|value| format!("{value} %")))
    };
    let latest = ui.model.load.back();
    div()
        .flex_none()
        .w(px(RAIL))
        .h_full()
        .pb(px(14.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .bg(palette.side)
        .border_r_1()
        .border_color(palette.line)
        .child(
            div()
                .flex_none()
                .w_full()
                .h(px(TITLEBAR))
                .window_control_area(WindowControlArea::Drag),
        )
        .children(items)
        .child(div().flex_1())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(value("load-cpu", latest.map(|s| s.cpu_percent)))
                .child(value(
                    "load-memory-short",
                    latest.map(hud_application::ports::system::SystemSample::memory_percent),
                )),
        )
}

/// What runs now, or how the last manual action ended.
fn footer(ui: &Ui<'_>) -> Option<Div> {
    let model = ui.model;
    let content = quitting(ui)
        .or_else(|| fast_forward(ui))
        .or_else(|| bulk(ui))
        .or_else(|| background(ui))?;
    let palette = ui.palette;
    Some(
        div()
            .flex_none()
            .min_h(px(44.))
            .px(px(if ui.narrow { 20. } else { 28. }))
            .flex()
            .items_center()
            .gap(px(14.))
            .border_t_1()
            .border_color(palette.line)
            .bg(palette.side)
            .text_size(px(13.))
            .children(content)
            .children((model.quit_when_done && !model.quitting).then(|| {
                div().flex_1().flex().justify_end().child(
                    ui.button("quit-now", ui.t("quit-now"), Some("q"), Kind::Plain)
                        .h(px(28.))
                        .on_click(ui.send(Msg::QuitNow)),
                )
            })),
    )
}

fn busy(ui: &Ui<'_>, text: String) -> Vec<AnyElement> {
    vec![ui.spinner(14.).into_any_element(), text.into_any_element()]
}

fn progress(ui: &Ui<'_>, done: usize, total: usize) -> [AnyElement; 2] {
    let permille = u16::try_from(done * 1000 / total.max(1)).unwrap_or(1000);
    let bar = ui.bar(permille, ui.palette.status(Status::Advisory), 6.);
    [
        div().w(px(220.)).flex().child(bar).into_any_element(),
        ui.note(format!("{done} / {total}")).into_any_element(),
    ]
}

fn quitting(ui: &Ui<'_>) -> Option<Vec<AnyElement>> {
    let model = ui.model;
    if model.quitting {
        return Some(busy(ui, ui.t("quitting")));
    }
    let waiting = model.quit_when_done && !model.jobs.is_empty();
    waiting.then(|| busy(ui, ui.tc("quit-waiting", model.jobs.len())))
}

fn fast_forward(ui: &Ui<'_>) -> Option<Vec<AnyElement>> {
    let notice = ui.model.fast_forward.as_ref()?;
    let repo = ui.model.repo_label(&notice.repo);
    let Some(result) = &notice.result else {
        return Some(busy(ui, ui.ta("ff-running", &[("repo", &repo)])));
    };
    let text = status::repo_text(result, ui.language);
    let text = match result {
        RepoState::UpToDate => ui.ta("ff-up-to-date", &[("repo", &repo)]),
        RepoState::Skipped(_) => ui.ta("ff-skipped", &[("repo", &repo), ("reason", &text)]),
        RepoState::Behind(_) | RepoState::FastForwarded(_) | RepoState::Error(_) => {
            format!("{repo}: {text}")
        }
    };
    let status = Status::of_repo(result, true);
    Some(vec![
        ui.symbol(status, 12.).into_any_element(),
        text.into_any_element(),
    ])
}

fn bulk(ui: &Ui<'_>) -> Option<Vec<AnyElement>> {
    let bulk = ui.model.bulk.as_ref()?;
    if bulk.finished_at.is_none() {
        let mut content = busy(ui, ui.t("bulk-running"));
        content.extend(progress(ui, bulk.done(), bulk.total));
        return Some(content);
    }
    let mut text = ui.tc("bulk-done", bulk.total - bulk.problems);
    let status = if bulk.problems == 0 {
        Status::Ok
    } else {
        text = format!("{text}, {}", ui.tc("bulk-problems", bulk.problems));
        Status::Caution
    };
    Some(vec![
        ui.symbol(status, 12.).into_any_element(),
        text.into_any_element(),
    ])
}

/// Scans, installations and checks.
fn background(ui: &Ui<'_>) -> Option<Vec<AnyElement>> {
    let model = ui.model;
    if let Some(scan) = model.scan {
        let text = ui.t(if scan.fetch {
            "scan-sync"
        } else {
            "scan-local"
        });
        let mut content = busy(ui, text);
        content.extend(progress(ui, scan.done, scan.total));
        return Some(content);
    }
    if !model.jobs.is_empty() {
        // What changes the system right now, else what is being prepared.
        let first = |wanted: fn(&JobState) -> bool| {
            let mut jobs = model.jobs.values();
            jobs.find(|job| wanted(&job.state))
        };
        let running = first(|state| *state == JobState::Installing)
            .or_else(|| first(|state| *state != JobState::Queued))
            .map(|job| updates::target_name(ui, &job.target));
        let mut text = ui.tc("jobs-running", model.jobs.len());
        if let Some(name) = running {
            text = format!("{text}: {name}");
        }
        return Some(busy(ui, text));
    }
    if model.syncing {
        return Some(busy(ui, ui.t("scan-sync")));
    }
    model
        .checking_updates
        .then(|| busy(ui, ui.t("checking-updates")))
}
