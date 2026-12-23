//! AI: usage per source for the chosen period.

use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, SharedString, div, px, relative};
use hud_application::ports::telemetry::{ClaudeTelemetry, ReceiverState};
use hud_application::ports::usage::UsageError;
use hud_application::usecases::telemetry::TelemetryStatus;
use hud_application::usecases::usage::{ModelUsage, PeriodUsage, SourceUsage};
use hud_domain::usage::{
    Accuracy, CostEstimate, PRICES_AS_OF, Period, PlanUsage, PlanWindow, Provider, TelemetryTotals,
    TokenUsage,
};

use super::Ui;
use super::widgets::{DISPLAY, Fact, Kind, bars};
use crate::format;
use crate::overview::{PLAN_CAUTION, billing, billing_name, provider_name, window_name};
use crate::status::Status;
use crate::theme::Palette;
use crate::update::{Msg, can_enable_telemetry};

fn period_name(period: Period) -> &'static str {
    match period {
        Period::Today => "period-today",
        Period::Last7Days => "period-7-days",
        Period::Last30Days => "period-30-days",
        Period::ThisMonth => "period-this-month",
        Period::LastMonth => "period-last-month",
    }
}

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let periods = Period::ALL.map(|period| {
        let key = period_name(period);
        ui.segment(key, ui.t(key), ui.model.period == period)
            .on_click(ui.send(Msg::ShowPeriod(period)))
    });
    let content = match &ui.model.usage {
        None => vec![ui.note(ui.t("ai-loading"))],
        Some(report) if report.sources.is_empty() => vec![ui.note(ui.t("ai-no-sources"))],
        Some(report) => report
            .sources
            .iter()
            .enumerate()
            .map(|(index, usage)| {
                source(ui, usage).when(index > 0, |block| {
                    block.pt(px(26.)).border_t_1().border_color(ui.palette.line)
                })
            })
            .collect(),
    };
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ui.header(
            "section-ai",
            "",
            [ui.segments(periods, None).into_any_element()],
        ))
        .child(ui.scroll("ai").pb(px(24.)).gap(px(26.)).children(content))
}

/// Everything about one tool.
fn source(ui: &Ui<'_>, usage: &SourceUsage) -> Div {
    let state = &usage.state;
    let block = div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(title(ui, usage))
        .when(state.provider == Provider::Claude, |block| {
            block.children(
                ui.model
                    .telemetry
                    .as_deref()
                    .map(|status| telemetry(ui, status)),
            )
        });
    if let Some(error) = &state.error {
        let (status, text) = match error {
            UsageError::NoLogs(path) => (Status::Neutral, ui.ta("ai-no-logs", &[("path", path)])),
            UsageError::Io(message) => (
                Status::Warning,
                ui.ta("ai-read-failed", &[("message", message)]),
            ),
        };
        return block.child(ui.state_line(status, text));
    }
    let unreadable = (state.unreadable > 0).then(|| {
        let count = usize::try_from(state.unreadable).unwrap_or(usize::MAX);
        ui.state_line(Status::Caution, ui.tc("ai-unreadable", count))
    });
    let period = usage.period(ui.model.period);
    block
        .children(period.map(|period| figures(ui, usage, period)))
        .children(period.map(|period| models(ui, usage, period)))
        .children(period.map(|period| {
            pair(
                ui,
                usage.plan.as_ref().map(|plan| plan_limits(ui, plan)),
                Some(activity(ui, period)),
            )
        }))
        .children(period.map(|period| {
            pair(
                ui,
                effort(ui, usage.state.provider, period),
                projects(ui, period),
            )
        }))
        .children(
            period
                .filter(|period| state.provider == Provider::Claude && shows_telemetry(ui, period))
                .map(|period| telemetry_totals(ui, period.telemetry.value)),
        )
        .children(unreadable)
}

fn title(ui: &Ui<'_>, usage: &SourceUsage) -> Div {
    let files = usize::try_from(usage.state.files).unwrap_or(usize::MAX);
    let date = format::date(PRICES_AS_OF, ui.language);
    let note = format!(
        "{}, {}",
        ui.tc("ai-files", files),
        ui.ta("ai-prices-as-of", &[("date", &date)])
    );
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x(px(14.))
        .child(
            div()
                .font_family(DISPLAY)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(19.))
                .child(ui.t(provider_name(usage.state.provider))),
        )
        .child(ui.note(note))
}

/// Two sections side by side, or below each other when there is no room.
fn pair(ui: &Ui<'_>, left: Option<Div>, right: Option<Div>) -> Div {
    div()
        .flex()
        .gap_x(px(40.))
        .gap_y(px(22.))
        .when(ui.narrow, Styled::flex_col)
        .children(
            left.into_iter()
                .chain(right)
                .map(|section| section.flex_1().min_w_0()),
        )
}

fn section(ui: &Ui<'_>, title: impl Into<SharedString>, note: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(ui.heading(title, note))
}

fn telemetry(ui: &Ui<'_>, status: &TelemetryStatus) -> Div {
    let (state, text) = match (&status.receiver, &status.claude) {
        (ReceiverState::Off, _) => (Status::Neutral, ui.t("telemetry-off")),
        (ReceiverState::Unavailable { port, reason }, _) => (
            Status::Warning,
            ui.ta(
                "telemetry-port-busy",
                &[("port", &port.to_string()), ("reason", reason)],
            ),
        ),
        (ReceiverState::Listening(port), ClaudeTelemetry::Enabled) => (
            Status::Ok,
            ui.ta("telemetry-enabled", &[("port", &port.to_string())]),
        ),
        (ReceiverState::Listening(_), ClaudeTelemetry::Disabled) => {
            (Status::Advisory, ui.t("telemetry-disabled"))
        }
        (ReceiverState::Listening(_), ClaudeTelemetry::Conflict(keys)) => (
            Status::Caution,
            ui.ta("telemetry-conflict", &[("keys", &keys.join(", "))]),
        ),
        (ReceiverState::Listening(_), ClaudeTelemetry::Unreadable(reason)) => (
            Status::Warning,
            ui.ta("telemetry-unreadable", &[("reason", reason)]),
        ),
    };
    let restart = ui.model.telemetry_requested && status.claude == ClaudeTelemetry::Enabled;
    let button = can_enable_telemetry(ui.model).then(|| {
        ui.button(
            "telemetry",
            ui.t("telemetry-enable"),
            Some("t"),
            Kind::Ghost,
        )
        .h(px(28.))
        .on_click(ui.send(Msg::AskTelemetry))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .text_size(px(13.))
                .text_color(ui.palette.muted)
                .child(ui.symbol(state, 11.))
                .child(text)
                .children(button),
        )
        .children(restart.then(|| ui.note(ui.t("telemetry-restart"))))
}

/// In front of a value that is not exact.
fn marker(accuracy: Accuracy) -> &'static str {
    match accuracy {
        Accuracy::Exact => "",
        Accuracy::Estimated => "≈ ",
        Accuracy::Partial => "~ ",
        Accuracy::Unavailable => "— ",
    }
}

/// Costs are never exact: they come from a price table.
fn cost_text(ui: &Ui<'_>, cost: CostEstimate, accuracy: Accuracy) -> String {
    let marker = match accuracy {
        Accuracy::Partial => "~ ",
        Accuracy::Exact | Accuracy::Estimated | Accuracy::Unavailable => "≈ ",
    };
    format!("{marker}{}", format::money(cost, ui.language))
}

fn share_text(share: Option<u16>) -> String {
    share.map_or_else(|| "—".to_owned(), format::percent)
}

fn figures(ui: &Ui<'_>, usage: &SourceUsage, period: &PeriodUsage) -> Div {
    let figure = |value: String, label: String| {
        div()
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
                div()
                    .font_family(DISPLAY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(26.))
                    .line_height(px(32.))
                    .child(value),
            )
            .child(ui.note(label))
    };
    let kpis = &period.kpis;
    let tokens = period.tokens;
    let provider = usage.state.provider;
    let responses = format!(
        "{} {}",
        ui.t("ai-responses-in"),
        ui.tc(
            "ai-sessions-count",
            usize::try_from(period.sessions.value).unwrap_or(usize::MAX)
        )
    );
    let reasoning = tokens.value.reasoning.map(|reasoning| {
        figure(
            format::compact(reasoning, ui.language),
            ui.ta(
                "ai-reasoning-share",
                &[("percent", &share_text(kpis.thinking))],
            ),
        )
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(48.))
        .gap_y(px(14.))
        .child(figure(
            format!(
                "{}{}",
                marker(tokens.accuracy),
                format::compact(tokens.value.total(), ui.language)
            ),
            ui.t("ai-tokens"),
        ))
        .child(figure(
            cost_text(ui, period.cost.value, period.cost.accuracy),
            ui.t(billing_name(billing(ui.model, provider))),
        ))
        .child(figure(share_text(kpis.cache_hit), ui.t("ai-cache-hit")))
        .child(figure(
            format::count(kpis.responses, ui.language),
            responses,
        ))
        .child(figure(
            format::count(kpis.tool_calls, ui.language),
            ui.t("ai-tool-calls"),
        ))
        .children(reasoning)
}

/// Three distinct colours for the largest models, then a quiet one.
fn model_color(palette: &Palette, index: usize) -> Hsla {
    match index {
        0 => palette.status(Status::Advisory),
        1 => palette.focus,
        2 => palette.status(Status::Caution),
        _ => palette.soft,
    }
}

fn models(ui: &Ui<'_>, usage: &SourceUsage, period: &PeriodUsage) -> Div {
    if period.models.is_empty() {
        return ui.note(ui.t("ai-no-usage"));
    }
    let palette = ui.palette;
    let shares = &period.kpis.models;
    let bar = div()
        .h(px(12.))
        .flex()
        .gap(px(2.))
        .rounded(px(3.))
        .overflow_hidden()
        .children(shares.iter().enumerate().map(|(index, (_, share))| {
            div()
                .h_full()
                .w(relative(f32::from(*share) / 1000.))
                .bg(model_color(&palette, index))
        }));
    let legend = div()
        .flex()
        .flex_wrap()
        .gap_x(px(20.))
        .gap_y(px(4.))
        .text_size(px(13.))
        .text_color(palette.muted)
        .children(shares.iter().enumerate().map(|(index, (model, share))| {
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(
                    div()
                        .size(px(10.))
                        .rounded(px(2.))
                        .bg(model_color(&palette, index)),
                )
                .child(format!(
                    "{} {}",
                    format::model_name(model),
                    format::percent(*share)
                ))
        }));
    section(ui, ui.t("ai-models"), ui.t("ai-of-fresh-tokens"))
        .child(bar)
        .child(legend)
        .child(table(ui, usage.state.provider, period))
}

/// Tokens per kind and cost for every model, with a total.
fn table(ui: &Ui<'_>, provider: Provider, period: &PeriodUsage) -> Div {
    let palette = ui.palette;
    let codex = provider == Provider::Codex;
    let mut headers = vec!["ai-model", "ai-responses", "ai-input", "ai-output"];
    // Codex does not write to the cache; it reports reasoning instead.
    headers.push(if codex {
        "ai-reasoning"
    } else {
        "ai-cache-write"
    });
    headers.extend(["ai-cache-read", "ai-cost"]);
    let line = |cells: Vec<String>, bold: bool| {
        div()
            .min_h(px(34.))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(palette.line)
            .children(cells.into_iter().enumerate().map(move |(index, text)| {
                div()
                    .flex_basis(relative(if index == 0 { 0.16 } else { 0.14 }))
                    .flex_shrink(1.)
                    .min_w_0()
                    .truncate()
                    .when(index > 0, |cell| cell.text_right().pl(px(10.)))
                    .when(index == 0 || bold, |cell| {
                        cell.font_weight(FontWeight::MEDIUM).text_color(palette.ink)
                    })
                    .child(text)
            }))
    };
    let cells = |name: String, responses: u64, tokens: &TokenUsage, cost: String| {
        let compact = |value| format::compact(value, ui.language);
        vec![
            name,
            format::count(responses, ui.language),
            compact(tokens.input),
            compact(tokens.output),
            compact(if codex {
                tokens.reasoning.unwrap_or(0)
            } else {
                tokens.cache_write_5m + tokens.cache_write_1h
            }),
            compact(tokens.cache_read),
            cost,
        ]
    };
    let row = |model: &ModelUsage| {
        let cost = model.cost.map_or_else(
            || "—".to_owned(),
            |cost| cost_text(ui, cost, Accuracy::Estimated),
        );
        line(
            cells(
                format::model_name(&model.model),
                model.responses,
                &model.tokens,
                cost,
            ),
            false,
        )
    };
    let total = (period.models.len() > 1).then(|| {
        line(
            cells(
                ui.t("ai-total"),
                period.kpis.responses,
                &period.tokens.value,
                cost_text(ui, period.cost.value, period.cost.accuracy),
            ),
            true,
        )
    });
    div()
        .flex()
        .flex_col()
        .text_size(px(13.))
        .text_color(palette.muted)
        .child(
            line(headers.into_iter().map(|key| ui.t(key)).collect(), false)
                .min_h(px(26.))
                .text_size(px(12.)),
        )
        .children(period.models.iter().map(row))
        .children(total)
}

fn activity(ui: &Ui<'_>, period: &PeriodUsage) -> Div {
    let palette = ui.palette;
    let values = &period.kpis.activity;
    let max = values.iter().copied().max().unwrap_or(0);
    let today = period.period == Period::Today;
    let labels = match period.period {
        Period::Today => ["0", "6", "12", "18", "24"]
            .map(|hour| ui.ta("ai-axis-hour", &[("hour", hour)]))
            .to_vec(),
        Period::Last7Days | Period::Last30Days | Period::ThisMonth => vec![
            ui.ta(
                "ago-days",
                &[("count", &values.len().saturating_sub(1).to_string())],
            ),
            ui.t("period-today"),
        ],
        Period::LastMonth => vec![ui.t("ai-axis-month-start"), ui.t("ai-axis-month-end")],
    };
    let note = ui.t(if today { "ai-per-hour" } else { "ai-per-day" });
    section(ui, ui.t("ai-activity"), note).child(
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(div().border_b_1().border_color(palette.rule).child(bars(
                values,
                max,
                64.,
                palette.muted,
                4.,
            )))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(12.))
                    .text_color(palette.soft)
                    .children(labels),
            ),
    )
}

fn effort(ui: &Ui<'_>, provider: Provider, period: &PeriodUsage) -> Option<Div> {
    // Codex logs say nothing about subagents, and its reasoning is above.
    if provider == Provider::Codex {
        return None;
    }
    let kpis = &period.kpis;
    Some(section(ui, ui.t("ai-effort"), "").child(ui.facts([
        Fact::new(
            ui.t("ai-subagents"),
            format!("{} {}", share_text(kpis.subagents), ui.t("ai-of-fresh")),
        ),
        Fact::new(
            ui.t("ai-thinking"),
            format!("{} {}", share_text(kpis.thinking), ui.t("ai-of-output")),
        ),
    ])))
}

/// Projects listed by name; the rest is summed up.
const PROJECTS: usize = 5;

fn projects(ui: &Ui<'_>, period: &PeriodUsage) -> Option<Div> {
    let projects = &period.kpis.projects;
    if projects.is_empty() {
        return None;
    }
    let listed = projects
        .iter()
        .take(PROJECTS)
        .map(|(name, share)| Fact::new(name.clone(), format::percent(*share)));
    let rest: u16 = projects
        .iter()
        .skip(PROJECTS)
        .map(|(_, share)| *share)
        .sum();
    let others = (rest > 0).then(|| Fact::new(ui.t("ai-other-projects"), format::percent(rest)));
    Some(
        section(ui, ui.t("ai-projects"), ui.t("ai-of-fresh-tokens"))
            .child(ui.facts(listed.chain(others))),
    )
}

fn plan_limits(ui: &Ui<'_>, plan: &PlanUsage) -> Div {
    let now = ui.model.wall;
    let seconds = u64::try_from(now.duration_since(plan.at).as_secs()).unwrap_or(0);
    let ago = format::ago(seconds, ui.language);
    let note = match &plan.plan {
        Some(name) => ui.ta(
            "plan-note",
            &[("plan", &format::title_case(name)), ("ago", &ago)],
        ),
        None => ui.ta("plan-as-of", &[("ago", &ago)]),
    };
    let rows = [
        (plan.primary, "plan-window-primary"),
        (plan.secondary, "plan-window-secondary"),
    ]
    .into_iter()
    .filter_map(|(window, fallback)| Some(plan_window(ui, &window?, fallback)));
    section(ui, ui.t("ai-plan"), note).children(rows)
}

fn plan_window(ui: &Ui<'_>, window: &PlanWindow, fallback: &str) -> Div {
    let palette = ui.palette;
    let model = ui.model;
    let time = format::clock(
        window.resets_at,
        model.wall,
        &model.environment.time_zone,
        ui.language,
    );
    let row = div()
        .flex()
        .items_center()
        .gap(px(14.))
        .text_size(px(13.))
        .child(
            div()
                .flex_none()
                .w(px(76.))
                .text_color(palette.muted)
                .child(window_name(ui.language, window, fallback)),
        );
    // After the reset it is only known that the limit started over.
    if !window.is_current(model.wall) {
        return row.child(ui.note(ui.ta("plan-reset-done", &[("time", &time)])));
    }
    let used = window.used_permille.min(1000);
    let status = if used >= PLAN_CAUTION {
        Status::Caution
    } else {
        Status::Advisory
    };
    row.child(ui.bar(used, palette.status(status), 10.))
        .child(
            div()
                .flex_none()
                .w(px(42.))
                .text_right()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format::percent(used)),
        )
        .child(
            ui.note(ui.ta("plan-resets", &[("time", &time)]))
                .flex_none()
                .w(px(140.)),
        )
}

/// Telemetry appears once Claude Code sends, or data from earlier exists.
fn shows_telemetry(ui: &Ui<'_>, period: &PeriodUsage) -> bool {
    let sending = ui
        .model
        .telemetry
        .as_ref()
        .is_some_and(|status| status.claude == ClaudeTelemetry::Enabled);
    sending || period.telemetry.value != TelemetryTotals::default()
}

fn telemetry_totals(ui: &Ui<'_>, totals: TelemetryTotals) -> Div {
    let duration = |ms: u64| format::duration(ms / 1_000);
    let count = |value: u64| usize::try_from(value).unwrap_or(usize::MAX);
    let lines = ui.ta(
        "ai-lines",
        &[
            ("added", &format::count(totals.lines_added, ui.language)),
            ("removed", &format::count(totals.lines_removed, ui.language)),
        ],
    );
    let cost = CostEstimate {
        micro_usd: totals.cost_micro_usd,
        prices_as_of: PRICES_AS_OF,
    };
    section(ui, ui.t("telemetry"), ui.t("telemetry-note")).child(
        ui.facts([
            Fact::new(
                ui.t("ai-active-time"),
                format!(
                    "~ {}",
                    ui.ta(
                        "ai-active-split",
                        &[
                            ("user", &duration(totals.active_user_ms)),
                            ("claude", &duration(totals.active_cli_ms)),
                        ],
                    )
                ),
            ),
            Fact::new(
                ui.t("ai-code"),
                format!(
                    "~ {lines}, {}, {}",
                    ui.tc("ai-commits", count(totals.commits)),
                    ui.tc("ai-pull-requests", count(totals.pull_requests))
                ),
            ),
            Fact::new(
                ui.t("ai-cost-claude"),
                format!("~ {}", format::money(cost, ui.language)),
            ),
        ])
        .max_w(px(520.)),
    )
}
