//! Log: actions of hud and the output of the selected one.

use std::ops::Range;
use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Role, SharedString, div, px, relative};
use hud_domain::action::{ActionKind, ActionRecord, Outcome, Trigger};

use super::Ui;
use super::widgets::{Kind, MONO};
use crate::format;
use crate::i18n::Language;
use crate::log::{self, Filter};
use crate::status::{self, Status};
use crate::update::Msg;

const ROW: f32 = 36.;
/// Widths of time, action, target, trigger, result and duration; the target
/// takes what the others leave.
const COLUMNS: [Option<f32>; 6] = [
    Some(120.),
    Some(120.),
    None,
    Some(90.),
    Some(160.),
    Some(76.),
];
/// Left out in a narrow window, so that targets stay readable; the filters
/// tell it, too.
const TRIGGER: usize = 3;

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let model = ui.model;
    let rows = log::visible(&model.actions, &model.log);
    let filters = Filter::ALL.map(|filter| {
        ui.segment(
            log::filter_name(filter),
            ui.t(log::filter_name(filter)),
            model.log.filter == filter,
        )
        .on_click(ui.send(Msg::FilterLog(filter)))
    });
    let tools = [
        ui.segments(filters, Some("f")).into_any_element(),
        ui.search(
            "search-log",
            &ui.t("log-search"),
            &model.log.query,
            model.log.searching,
        )
        .on_click(ui.send(Msg::StartSearch))
        .into_any_element(),
        ui.button("reload-log", ui.t("log-reload"), Some("r"), Kind::Ghost)
            .on_click(ui.send(Msg::Refresh))
            .into_any_element(),
    ];
    let list = if rows.is_empty() {
        let key = if model.actions.is_empty() {
            "log-empty"
        } else {
            "log-no-match"
        };
        ui.note(ui.t(key)).pt(px(12.)).into_any_element()
    } else {
        ui.list("actions", rows.len(), &ui.scrolls.log, draw_rows)
            .size_full()
            .into_any_element()
    };
    let expanded = model.log.expanded;
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .pb(px(24.))
        .child(ui.header("section-log", "", tools))
        .child(
            div()
                .flex_1()
                .min_h(px(110.))
                .flex()
                .flex_col()
                .child(head(ui))
                .child(div().flex_1().min_h_0().child(list)),
        )
        .children(rows.get(model.log.selected).map(|record| {
            details(ui, record)
                .flex_none()
                .h(relative(if expanded { 0.68 } else { 0.3 }))
        }))
}

fn cell(column: usize) -> Div {
    let cell = div().min_w_0().px(px(10.)).truncate();
    match COLUMNS[column] {
        Some(width) => cell.flex_none().w(px(width)),
        None => cell.flex_1(),
    }
}

fn head(ui: &Ui<'_>) -> Div {
    let keys = [
        "log-time",
        "log-action",
        "log-target",
        "log-trigger",
        "log-result",
        "log-duration",
    ];
    div()
        .flex_none()
        .pb(px(7.))
        .flex()
        .border_b_1()
        .border_color(ui.palette.line)
        .text_size(px(12.))
        .text_color(ui.palette.soft)
        .children(
            keys.into_iter()
                .enumerate()
                .filter(|(column, _)| !ui.narrow || *column != TRIGGER)
                .map(|(column, key)| cell(column).child(ui.t(key))),
        )
}

fn draw_rows(ui: &Ui<'_>, range: Range<usize>) -> Vec<AnyElement> {
    let rows = log::visible(&ui.model.actions, &ui.model.log);
    range
        .filter_map(|index| Some(action(ui, rows.get(index)?, index).into_any_element()))
        .collect()
}

fn kind_name(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Fetch => "action-fetch",
        ActionKind::FastForward => "action-fast-forward",
        ActionKind::Install => "action-install",
    }
}

fn trigger_name(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Auto => "trigger-auto",
        Trigger::Manual => "trigger-manual",
    }
}

/// `0,4 s` below a minute, else `2 min`.
fn duration(record: &ActionRecord, language: Language) -> Option<String> {
    let elapsed = record.finished_at?.duration_since(record.started_at);
    let millis = u64::try_from(elapsed.as_millis()).unwrap_or(0);
    if millis >= 60_000 {
        return Some(format::duration(millis / 1_000));
    }
    if millis >= 10_000 {
        return Some(format!("{} s", millis / 1_000));
    }
    let separator = match language {
        Language::De => ',',
        Language::En => '.',
    };
    Some(format!(
        "{}{separator}{} s",
        millis / 1_000,
        millis % 1_000 / 100
    ))
}

fn action(ui: &Ui<'_>, record: &ActionRecord, index: usize) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    let selected = ui.model.log.selected == index;
    let (status, result) = status::of_outcome(record.outcome.as_ref(), ui.language);
    let time = format::date_time(
        record.started_at,
        &ui.model.environment.time_zone,
        ui.language,
    );
    let target = ui.model.tilde(Path::new(&record.target));
    let kind = ui.t(kind_name(record.kind));
    let quiet = matches!(status, Status::Ok | Status::Neutral);
    div()
        .id(SharedString::from(format!("action-{}", record.id.0)))
        .role(Role::ListBoxOption)
        .aria_label(format!("{time}, {kind}, {target}, {result}"))
        .aria_selected(selected)
        .h(px(ROW))
        .w_full()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(palette.line)
        .text_size(px(13.))
        .text_color(palette.muted)
        .cursor_pointer()
        .map(|row| {
            if selected {
                row.bg(palette.tint)
            } else {
                row.hover(move |style| style.bg(palette.raised))
            }
        })
        .child(
            cell(0)
                .when(selected, |cell| {
                    cell.text_color(palette.focus)
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(time),
        )
        .child(cell(1).child(kind))
        .child(
            cell(2)
                .font_family(MONO)
                .text_size(px(12.))
                .text_color(palette.ink)
                .child(target),
        )
        .children((!ui.narrow).then(|| cell(TRIGGER).child(ui.t(trigger_name(record.trigger)))))
        .child(
            cell(4)
                .flex()
                .items_center()
                .gap(px(9.))
                .when(!quiet, |cell| cell.text_color(palette.status(status)))
                .child(if record.outcome.is_none() {
                    ui.spinner(12.)
                } else {
                    ui.symbol(status, 11.)
                })
                .child(div().min_w_0().truncate().child(result)),
        )
        .child(cell(5).children(duration(record, ui.language)))
        .on_click(ui.send(Msg::SelectAction(index)))
}

fn details(ui: &Ui<'_>, record: &ActionRecord) -> Div {
    let palette = ui.palette;
    let (status, result) = status::of_outcome(record.outcome.as_ref(), ui.language);
    let result = match duration(record, ui.language) {
        Some(duration) => ui.ta(
            "log-result-after",
            &[("result", &result), ("duration", &duration)],
        ),
        None => result,
    };
    let expanded = ui.model.log.expanded;
    let toggle = ui.t(if expanded {
        "log-collapse"
    } else {
        "log-expand"
    });
    let output = log::output(record).map(str::trim_end);
    let body = match (output, &record.outcome) {
        (Some(output), _) => ui.code(output.to_owned()),
        (None, Some(Outcome::Succeeded)) => ui.note(ui.t("log-no-output-ok")),
        (None, _) => ui.note(ui.t("log-no-output")),
    };
    div()
        .p(px(18.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .rounded(px(10.))
        .bg(palette.raised)
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(ui.model.tilde(Path::new(&record.target))),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(palette.status(status))
                        .child(result),
                )
                .child(div().flex_1())
                .child(
                    ui.button("expand", toggle, Some("↵"), Kind::Plain)
                        .on_click(ui.send(Msg::ExpandDetails(!expanded))),
                ),
        )
        .children(
            record
                .summary
                .as_ref()
                .map(|summary| ui.note(summary.clone()).flex_none()),
        )
        .child(
            div()
                .id("output")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body),
        )
}
