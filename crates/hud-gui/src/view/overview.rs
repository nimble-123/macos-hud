//! Overview: open messages, AI usage of today and both activity calendars.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Role, SharedString, Stateful, div, px};
use hud_domain::activity::ActivityCalendar;
use jiff::civil::Weekday;

use super::Ui;
use super::widgets::{DISPLAY, Kind, Tooltip, icon_svg};
use crate::calendar::{Calendar, Day};
use crate::format;
use crate::overview::{self, Notice};
use crate::status::Status;
use crate::theme::Activity;
use crate::update::{Msg, everything};

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let model = ui.model;
    let notices = overview::notices(model);
    let checked = overview::last_check(model);
    let note = if notices.is_empty() {
        String::new()
    } else {
        checked.clone()
    };
    let check = ui
        .button("check", ui.t("check"), Some("r"), Kind::Ghost)
        .on_click(ui.send(Msg::Refresh))
        .into_any_element();
    let all = everything(model).map(|_| {
        ui.button(
            "everything",
            ui.t("update-everything"),
            Some("a"),
            Kind::Primary,
        )
        .on_click(ui.send(Msg::AskEverything))
        .into_any_element()
    });
    let palette = ui.palette;
    let messages: AnyElement = if notices.is_empty() {
        calm(ui, checked).into_any_element()
    } else {
        div()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(palette.line)
            .children(notices.iter().map(|notice| message(ui, notice)))
            .into_any_element()
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ui.header(
            "section-overview",
            note,
            [Some(check), all].into_iter().flatten(),
        ))
        .child(
            ui.scroll("overview")
                .pb(px(24.))
                .gap(px(22.))
                .child(messages)
                .children(ai_today(ui))
                .children(
                    model
                        .usage
                        .as_ref()
                        .and_then(|usage| calendar(ui, Activity::Ai, &usage.calendar)),
                )
                .children(
                    model
                        .git_activity
                        .as_ref()
                        .and_then(|activity| calendar(ui, Activity::Git, activity)),
                ),
        )
}

/// Nothing deviates, or nothing is known yet.
fn calm(ui: &Ui<'_>, checked: String) -> Div {
    let palette = ui.palette;
    let known = ui.model.last_sync.is_some();
    let text = if known {
        format!("{} {checked}.", ui.t("overview-calm"))
    } else if checked.is_empty() {
        ui.t("overview-calm")
    } else {
        checked
    };
    div()
        .flex_none()
        .py(px(26.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_b_1()
        .border_color(palette.line)
        .text_size(px(17.))
        .text_color(palette.muted)
        .child(if known {
            ui.symbol(Status::Neutral, 16.)
        } else {
            ui.spinner(16.)
        })
        .child(text)
}

fn message(ui: &Ui<'_>, notice: &Notice) -> AnyElement {
    let palette = ui.palette;
    let row = div()
        .flex_none()
        .min_h(px(44.))
        .py(px(5.))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(palette.line)
        .child(ui.symbol(notice.status, 14.))
        .child(
            div()
                .flex_none()
                .w(px(230.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.status(notice.status))
                .child(notice.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .text_color(palette.muted)
                .child(notice.detail.clone()),
        );
    let Some(section) = notice.section else {
        return row.into_any_element();
    };
    row.child(icon_svg("folded", 10., palette.soft))
        .id(notice.title.clone())
        .role(Role::Link)
        .aria_label(format!("{}: {}", notice.title, notice.detail))
        .cursor_pointer()
        .hover(move |style| style.bg(palette.raised))
        .on_click(ui.send(Msg::Open(section)))
        .into_any_element()
}

fn ai_today(ui: &Ui<'_>) -> Option<Div> {
    let today = overview::ai_today(ui.model)?;
    let figure = |text: String| {
        div()
            .font_family(DISPLAY)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(px(22.))
            .child(text)
    };
    let names: Vec<String> = today
        .sources
        .iter()
        .map(|provider| ui.t(overview::provider_name(*provider)))
        .collect();
    let tokens = format::compact(today.tokens, ui.language);
    let note = format!(
        "{}, {}",
        ui.t(overview::billing_name(today.billing)),
        names.join(", ")
    );
    Some(
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_x(px(20.))
            .child(ui.heading(ui.t("overview-ai-today"), ""))
            .child(figure(ui.ta("ai-tokens-count", &[("count", &tokens)])))
            .child(figure(format!(
                "≈ {}",
                format::money(today.cost, ui.language)
            )))
            .child(ui.note(note)),
    )
}

/// Distance of two days.
const PITCH: f32 = 14.;
const CELL: f32 = 11.;
const LABELS: f32 = 30.;
const FACTS: f32 = 170.;
const WEEKS: usize = 53;

/// As many weeks as fit next to the totals, at least a quarter.
fn weeks_for(width: f32) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to a small positive number"
    )]
    let weeks = ((width - LABELS - FACTS) / PITCH).clamp(13., 53.) as usize;
    weeks.min(WEEKS)
}

/// A day of the calendar; its tooltip names the date and the count.
fn day(ui: &Ui<'_>, activity: Activity, day: &Day) -> Stateful<Div> {
    let palette = ui.palette;
    let kit = ui.kit;
    let Day { date, count, level } = *day;
    let (name, unit) = match activity {
        Activity::Ai => ("ai", "calendar-day-responses"),
        Activity::Git => ("git", "calendar-day-commits"),
    };
    let id = format!("{name}-{date}");
    let group = SharedString::from(id.clone());
    // As large as the distance of two days, so there are no gaps in between.
    div()
        .id(id.clone())
        .debug_selector(move || id)
        .group(group.clone())
        .absolute()
        .size(px(PITCH))
        .child(
            div()
                .size(px(CELL))
                .bg(palette.heat(activity, level))
                .group_hover(group, move |style| {
                    style.border_1().border_color(palette.ink)
                }),
        )
        .tooltip_show_delay(Duration::ZERO)
        .tooltip(move |_, cx| {
            let weekday = kit.t(weekday_name(date.weekday()));
            let count = usize::try_from(count).unwrap_or(usize::MAX);
            cx.new(|_| Tooltip {
                palette,
                title: format!("{weekday}, {}", format::date(date, kit.language)).into(),
                value: kit.tc(unit, count).into(),
            })
            .into()
        })
}

fn weekday_name(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "day-mon",
        Weekday::Tuesday => "day-tue",
        Weekday::Wednesday => "day-wed",
        Weekday::Thursday => "day-thu",
        Weekday::Friday => "day-fri",
        Weekday::Saturday => "day-sat",
        Weekday::Sunday => "day-sun",
    }
}

fn calendar(ui: &Ui<'_>, activity: Activity, source: &ActivityCalendar) -> Option<Div> {
    let calendar = Calendar::new(source, weeks_for(ui.width - 56.))?;
    let palette = ui.palette;
    let (title, unit) = match activity {
        Activity::Ai => ("calendar-ai", "calendar-responses"),
        Activity::Git => ("calendar-git", "calendar-commits"),
    };
    let total = format::count(calendar.total, ui.language);
    let label = |left: f32, top: f32, text: String| {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .text_size(px(11.))
            .line_height(px(12.))
            .text_color(palette.soft)
            .child(text)
    };
    let column = |week: usize| f32::from(u16::try_from(week).unwrap_or(0)) * PITCH;
    let months = calendar
        .months
        .iter()
        .map(|(week, month)| label(LABELS + column(*week), 0., ui.t(&format!("month-{month}"))))
        .collect::<Vec<_>>();
    let days = [(0., "day-mon"), (2., "day-wed"), (4., "day-fri")]
        .map(|(row, key)| label(0., 18. + row * PITCH, ui.t(key)));
    let cells = calendar.days.iter().enumerate().map(|(index, day)| {
        let row = f32::from(u8::try_from(index % 7).unwrap_or(0));
        self::day(ui, activity, day)
            .left(px(LABELS + column(index / 7)))
            .top(px(18. + row * PITCH))
    });
    let fact = |text: String| div().child(text);
    Some(
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(ui.heading(ui.t(title), ui.tc("calendar-weeks", calendar.weeks)))
            .child(
                div()
                    .flex()
                    .gap(px(24.))
                    .child(
                        div()
                            .id(title)
                            .role(Role::Image)
                            .aria_label(format!("{}: {total} {}", ui.t(title), ui.t(unit)))
                            .relative()
                            .flex_none()
                            .w(px(LABELS + column(calendar.weeks)))
                            .h(px(18. + 7. * PITCH))
                            .children(cells)
                            .children(months)
                            .children(days),
                    )
                    .child(
                        div()
                            .flex_none()
                            .pt(px(14.))
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .text_size(px(13.))
                            .text_color(palette.muted)
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(palette.ink)
                                            .child(total),
                                    )
                                    .child(ui.t(unit)),
                            )
                            .child(fact(ui.tc("calendar-active-days", calendar.active_days)))
                            .child(fact(ui.tc("calendar-streak", calendar.longest_streak))),
                    ),
            ),
    )
}
