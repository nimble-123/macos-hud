//! Workspaces: list of repositories and the details of the selected one.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Div, FontWeight, HighlightStyle, Role, SharedString, StyledText, div, px, relative,
};
use hud_application::usecases::workspaces::{RepoReport, RepoState, WorkspaceReport};
use hud_domain::git::Head;

use super::Ui;
use super::widgets::{Fact, Kind, MONO};
use crate::repos::{self, Group, Row, Selection};
use crate::status::{self, Status};
use crate::update::Msg;

const ROW: f32 = 34.;
const INDENT: f32 = 22.;

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let model = ui.model;
    let rows = repos::rows(model);
    let list = if model.workspaces.is_empty() {
        ui.note(ui.t("ws-none")).into_any_element()
    } else {
        ui.list("repos", rows.len(), &ui.scrolls.repos, draw_rows)
            .size_full()
            .into_any_element()
    };
    let details = repos::selected_index(model, &rows).map(|index| inspector(ui, &rows[index]));
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(20.))
        .pb(px(24.))
        .when(ui.narrow, Styled::flex_col)
        .child(div().flex_1().min_w_0().min_h_0().child(list))
        .children(details.map(|details| {
            div()
                .id("repo-details")
                .flex_none()
                .overflow_y_scroll()
                .map(|pane| {
                    if ui.narrow {
                        pane.max_h(relative(0.5))
                    } else {
                        pane.w(px(310.)).max_h_full()
                    }
                })
                .child(details)
        }));
    let hits: Option<usize> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Workspace { hits, .. } => *hits,
            Row::Repo { .. } | Row::UpToDate { .. } | Row::Empty => None,
        })
        .reduce(|sum, hits| sum + hits);
    let note = match hits {
        Some(hits) => ui.tc("ws-hits", hits),
        None => ui.tc("repo-count", model.repo_reports().count()),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ui.header("section-workspaces", note, tools(ui)))
        .child(body)
}

fn tools(ui: &Ui<'_>) -> Vec<AnyElement> {
    let view = &ui.model.repos;
    let scope = [("ws-deviations", false), ("ws-all", true)].map(|(key, all)| {
        ui.segment(key, ui.t(key), view.all == all)
            .on_click(ui.send(Msg::ShowAllRepos(all)))
    });
    let order = [("ws-by-name", false), ("ws-by-status", true)].map(|(key, by_status)| {
        ui.segment(key, ui.t(key), view.by_status == by_status)
            .on_click(ui.send(Msg::SortByStatus(by_status)))
    });
    vec![
        ui.segments(scope, Some("v")).into_any_element(),
        ui.segments(order, Some("s")).into_any_element(),
        ui.search(
            "search-repos",
            &ui.t("ws-search"),
            &view.query,
            view.searching,
        )
        .on_click(ui.send(Msg::StartSearch))
        .into_any_element(),
        ui.button("check", ui.t("check"), Some("r"), Kind::Ghost)
            .on_click(ui.send(Msg::Refresh))
            .into_any_element(),
    ]
}

fn draw_rows(ui: &Ui<'_>, range: Range<usize>) -> Vec<AnyElement> {
    let rows = repos::rows(ui.model);
    let selected = repos::selected_index(ui.model, &rows);
    range
        .filter_map(|index| Some(row(ui, rows.get(index)?, Some(index) == selected)))
        .collect()
}

fn row(ui: &Ui<'_>, row: &Row<'_>, selected: bool) -> AnyElement {
    match row {
        Row::Workspace { report, open, hits } => {
            workspace(ui, report, *open, *hits, selected).into_any_element()
        }
        Row::Repo {
            report,
            base,
            level,
            group,
        } => {
            let path = report.repo.as_path();
            let name = path
                .strip_prefix(base)
                .ok()
                .filter(|name| !name.as_os_str().is_empty())
                .map_or_else(|| ui.model.tilde(path), |name| name.display().to_string());
            repo(ui, report, &name, *level, group.as_ref(), selected).into_any_element()
        }
        Row::UpToDate { count, every } => {
            let key = if *every {
                "ws-every-up-to-date"
            } else {
                "ws-more-up-to-date"
            };
            quiet(ui, ui.tc(key, *count)).into_any_element()
        }
        Row::Empty => {
            let scanning = ui.model.scan.is_some() || ui.model.syncing;
            let key = if scanning { "ws-scanning" } else { "ws-empty" };
            quiet(ui, ui.t(key)).into_any_element()
        }
    }
}

fn quiet(ui: &Ui<'_>, text: String) -> Div {
    ui.note(text).h(px(ROW)).pl(px(54.)).flex().items_center()
}

/// Row shell; the selected one is tinted.
fn line(
    ui: &Ui<'_>,
    id: SharedString,
    label: String,
    selected: bool,
    selection: Selection,
) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    div()
        .id(id)
        .role(Role::ListBoxOption)
        .aria_label(label)
        .aria_selected(selected)
        .h(px(ROW))
        .w_full()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .map(|row| {
            if selected {
                row.bg(palette.tint)
            } else {
                row.hover(move |style| style.bg(palette.raised))
            }
        })
        .on_click(ui.send(Msg::Select(selection)))
}

/// Triangle that opens and closes a group without selecting it twice.
fn fold(ui: &Ui<'_>, path: &std::path::Path, open: bool) -> impl IntoElement {
    let send = ui.send(Msg::Fold(path.to_path_buf(), !open));
    div()
        .id(SharedString::from(format!("fold-{}", path.display())))
        .role(Role::Button)
        .aria_label(ui.t(if open { "ws-close" } else { "ws-open" }))
        .aria_expanded(open)
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .child(ui.fold(open))
        .on_click(send)
}

fn counts(ui: &Ui<'_>, deviations: Vec<(Status, usize)>) -> Vec<Div> {
    deviations
        .into_iter()
        .map(|(status, count)| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(13.))
                .text_color(ui.palette.status(status))
                .child(ui.symbol(status, 10.))
                .child(count.to_string())
        })
        .collect()
}

fn workspace_note(ui: &Ui<'_>, report: &WorkspaceReport, hits: Option<usize>) -> String {
    let Some(repos) = &report.repos else {
        return ui.t("ws-unavailable");
    };
    if let Some(hits) = hits {
        return ui.tc("ws-hits", hits);
    }
    let mut parts = vec![ui.tc("repo-count", repos.len())];
    if !repos.is_empty() && repos::deviations(ui.model, repos).is_empty() {
        parts.push(ui.t("ws-all-current"));
    }
    if !report.auto_fast_forward {
        parts.push(ui.t("ws-auto-off"));
    }
    parts.join(", ")
}

fn workspace(
    ui: &Ui<'_>,
    report: &WorkspaceReport,
    open: bool,
    hits: Option<usize>,
    selected: bool,
) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    let path = ui.model.tilde(report.workspace.as_path());
    let note = workspace_note(ui, report, hits);
    let missing = report.repos.is_none();
    let deviations = report
        .repos
        .as_ref()
        .map_or_default(|repos| repos::deviations(ui.model, repos));
    line(
        ui,
        SharedString::from(format!("workspace-{path}")),
        format!("{path}, {note}"),
        selected,
        Selection::Workspace(report.workspace.clone()),
    )
    .child(if missing {
        div()
            .flex_none()
            .w(px(20.))
            .flex()
            .justify_center()
            .child(ui.symbol(Status::Warning, 12.))
            .into_any_element()
    } else {
        fold(ui, report.workspace.as_path(), open).into_any_element()
    })
    .child(
        div()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if selected { palette.focus } else { palette.ink })
            .child(path),
    )
    .child(
        div()
            .flex_none()
            .text_size(px(13.))
            .text_color(if missing {
                palette.status(Status::Warning)
            } else {
                palette.soft
            })
            .child(note),
    )
    .children(counts(ui, deviations))
}

/// `↑1 ↓2`, or nothing when the branch matches its upstream.
fn distance(report: &RepoReport) -> String {
    let Some(status) = repos::current_status(report) else {
        return String::new();
    };
    let part = |arrow: char, count: u32| (count > 0).then(|| format!("{arrow}{count}"));
    [part('↑', status.ahead), part('↓', status.behind)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

fn head_name(ui: &Ui<'_>, report: &RepoReport) -> String {
    match report.status.as_ref().map(|status| &status.head) {
        Some(Head::Branch(name)) => name.as_str().to_owned(),
        Some(Head::Detached) => ui.t("branch-detached"),
        None => String::new(),
    }
}

/// `text` with the part that matches the search highlighted.
fn marked(ui: &Ui<'_>, text: String) -> StyledText {
    let query = ui.model.repos.query.to_lowercase();
    let found = (!query.is_empty())
        .then(|| text.to_lowercase().find(&query))
        .flatten()
        .map(|start| start..start + query.len())
        // Lowercasing can move positions; only mark what is really there.
        .filter(|range| text.get(range.clone()).is_some());
    let style = HighlightStyle {
        color: Some(ui.palette.focus),
        font_weight: Some(FontWeight::SEMIBOLD),
        background_color: Some(ui.palette.tint),
        ..HighlightStyle::default()
    };
    StyledText::new(text).with_highlights(found.map(|range| (range, style)))
}

fn repo(
    ui: &Ui<'_>,
    report: &RepoReport,
    name: &str,
    level: usize,
    group: Option<&Group>,
    selected: bool,
) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    let status = ui.model.repo_status(report);
    let quiet = status == Status::Neutral;
    let running = ui.model.is_fast_forwarding(&report.repo);
    let mut state = if running {
        ui.t("ws-fast-forwarding")
    } else {
        status::repo_text(&report.state, ui.language)
    };
    if let Some(group) = group {
        state = format!("{state}, {}", ui.tc("ws-nested", group.nested));
    }
    let closed = group.filter(|group| !group.open);
    let level = f32::from(u8::try_from(level).unwrap_or(u8::MAX));
    let name_cell = div()
        .flex_basis(relative(if ui.narrow { 0.55 } else { 0.4 }))
        .flex_grow(1.)
        .flex_shrink(1.)
        .min_w_0()
        .pl(px(level * INDENT))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(match group {
            Some(group) => fold(ui, report.repo.as_path(), group.open).into_any_element(),
            None => div().flex_none().w(px(20.)).into_any_element(),
        })
        .child(if running {
            ui.spinner(13.)
        } else {
            ui.symbol(status, 12.)
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .when(selected, |name| name.font_weight(FontWeight::SEMIBOLD))
                .text_color(if selected {
                    palette.focus
                } else if quiet {
                    palette.muted
                } else {
                    palette.ink
                })
                .child(marked(ui, name.to_owned())),
        )
        .children(closed.map_or_default(|group| counts(ui, group.deviations.clone())));
    let mono = |text: AnyElement, color| {
        div()
            .min_w_0()
            .truncate()
            .font_family(MONO)
            .text_size(px(12.))
            .text_color(color)
            .child(text)
    };
    line(
        ui,
        SharedString::from(format!("repo-{}", report.repo.as_path().display())),
        format!("{name}, {state}"),
        selected,
        Selection::Repo(report.repo.clone()),
    )
    .child(name_cell)
    .when(!ui.narrow, |row| {
        let branch = marked(ui, head_name(ui, report)).into_any_element();
        row.child(
            mono(branch, palette.soft)
                .flex_basis(relative(0.18))
                .flex_shrink(1.),
        )
        .child(
            mono(distance(report).into_any_element(), palette.muted)
                .flex_none()
                .w(px(62.)),
        )
    })
    .child(
        div()
            .flex_basis(relative(if ui.narrow { 0.45 } else { 0.32 }))
            .flex_shrink(1.)
            .min_w_0()
            .truncate()
            .text_size(px(13.))
            .text_color(if quiet {
                palette.soft
            } else {
                palette.status(status)
            })
            .child(state),
    )
}

fn inspector(ui: &Ui<'_>, row: &Row<'_>) -> Div {
    match row {
        Row::Repo { report, .. } => repo_details(ui, report),
        Row::Workspace { report, .. } => workspace_details(ui, report),
        // These rows cannot be selected.
        Row::UpToDate { .. } | Row::Empty => div(),
    }
}

fn repo_details(ui: &Ui<'_>, report: &RepoReport) -> Div {
    let path = report.repo.as_path();
    let name = path
        .file_name()
        .map_or_else(|| ui.model.tilde(path), |name| name.display().to_string());
    let status = ui.model.repo_status(report);
    let running = ui.model.is_fast_forwarding(&report.repo);
    let can = ui.model.can_fast_forward(report);
    let action = (can || running).then(|| {
        let label = ui.t(if running {
            "ws-fast-forwarding"
        } else {
            "ws-fast-forward"
        });
        let button = ui
            .button("fast-forward", label, can.then_some("f"), Kind::Primary)
            .w_full();
        if can {
            button.on_click(ui.send(Msg::FastForward(report.repo.clone())))
        } else {
            button.opacity(0.6).cursor_default()
        }
    });
    let facts = repos::current_status(report).map(|git| {
        let mut facts = vec![Fact::mono(ui.t("repo-branch"), head_name(ui, report))];
        if let Some(upstream) = &git.upstream {
            facts.push(Fact::mono(ui.t("repo-upstream"), upstream.name.clone()));
        }
        if let Some(oid) = &git.head_oid {
            facts.push(Fact::mono(ui.t("repo-local"), short(oid.as_str())));
        }
        if let Some(oid) = git.upstream.as_ref().map(|upstream| &upstream.oid) {
            facts.push(Fact::mono(ui.t("repo-remote"), short(oid.as_str())));
        }
        for (key, count) in [
            ("repo-ahead", git.ahead),
            ("repo-behind", git.behind),
            ("repo-changed", git.tracked_changes),
            ("repo-untracked", git.untracked),
        ] {
            facts.push(Fact::new(ui.t(key), count.to_string()));
        }
        ui.facts(facts)
    });
    let untracked = report.status.as_ref().is_some_and(|git| git.untracked > 0);
    let hint = match (&report.state, untracked) {
        (RepoState::Behind(_), true) => Some("repo-hint-untracked"),
        (RepoState::UpToDate | RepoState::FastForwarded(_), _) => None,
        _ => Some("repo-hint-safe"),
    };
    ui.inspector(name, ui.model.tilde(path), true)
        .child(ui.state_line(status, status::repo_text(&report.state, ui.language)))
        .children(action)
        .children(facts)
        .children(hint.map(|key| ui.note(ui.t(key))))
}

/// The first seven digits, as Git shows them.
fn short(oid: &str) -> String {
    oid.chars().take(7).collect()
}

fn workspace_details(ui: &Ui<'_>, report: &WorkspaceReport) -> Div {
    let path = ui.model.tilde(report.workspace.as_path());
    let name = report
        .workspace
        .as_path()
        .file_name()
        .map_or_else(|| path.clone(), |name| name.display().to_string());
    let state = match (&report.repos, &report.unavailable) {
        (Some(_), _) => None,
        (None, Some(reason)) => Some(format!("{}: {reason}", ui.t("ws-unavailable"))),
        (None, None) => Some(ui.t("ws-unavailable")),
    };
    let mut facts = Vec::new();
    if let Some(repos) = &report.repos {
        facts.push(Fact::new(ui.t("ws-repos"), repos.len().to_string()));
        for (status, count) in repos::deviations(ui.model, repos) {
            let key = match status {
                Status::Warning => "ws-problems",
                Status::Caution => "ws-skipped",
                Status::Neutral | Status::Ok | Status::Advisory => "ws-behind",
            };
            facts.push(Fact::new(ui.t(key), count.to_string()));
        }
    }
    facts.push(Fact::new(
        ui.t("ws-auto"),
        ui.t(if report.auto_fast_forward {
            "switch-on"
        } else {
            "switch-off"
        }),
    ));
    ui.inspector(name, path, true)
        .children(state.map(|text| ui.state_line(Status::Warning, text)))
        .child(ui.facts(facts))
}
