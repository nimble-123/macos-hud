//! Settings: everything that can be changed without editing the config file.

use gpui::prelude::*;
use gpui::{AnyElement, Div, Role, SharedString, Stateful, div, px};
use hud_application::settings::{
    AutoInstallKind, LanguagePreference, OverviewInsight, SettingsChange, ThemePreference,
};
use hud_domain::WorkspacePath;

use super::Ui;
use super::widgets::{Kind, MONO, icon_svg};
use crate::i18n::Language;
use crate::overview::provider_name;
use crate::settings_rows::{self, LANGUAGES, SettingsRow, THEMES};
use crate::status::Status;
use crate::update::Msg;

/// Heading of the group a row belongs to.
fn group(row: &SettingsRow) -> &'static str {
    match row {
        SettingsRow::Language | SettingsRow::Theme => "settings-display",
        SettingsRow::Workspace(_) | SettingsRow::AddWorkspace | SettingsRow::ScanDepth => {
            "settings-workspaces"
        }
        SettingsRow::AutoInstall(_) => "settings-auto-install",
        SettingsRow::AiSource(_) => "settings-ai-sources",
        SettingsRow::Insight(_) => "settings-overview",
    }
}

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let model = ui.model;
    let rows = settings_rows::rows(&model.preferences);
    let mut groups: Vec<(&'static str, Vec<AnyElement>)> = Vec::new();
    for (index, setting) in rows.iter().enumerate() {
        let selected = model.settings_cursor == Some(index);
        let element = row(ui, setting, selected).into_any_element();
        let title = group(setting);
        match groups.last_mut() {
            Some((last, elements)) if *last == title => elements.push(element),
            _ => groups.push((title, vec![element])),
        }
    }
    let mut columns = groups.into_iter().map(|(title, rows)| {
        let note = if title == "settings-workspaces" {
            ui.t("ws-auto")
        } else {
            String::new()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(9.))
            .child(ui.heading(ui.t(title), note))
            .child(div().flex().flex_col().children(rows))
    });
    let left: Vec<Div> = columns.by_ref().take(2).collect();
    let right: Vec<Div> = columns.collect();
    let column = |groups: Vec<Div>| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(26.))
            .children(groups)
    };
    let reload = ui
        .button("reload", ui.t("settings-reload"), Some("r"), Kind::Ghost)
        .on_click(ui.send(Msg::Refresh))
        .into_any_element();
    let rejected = model.settings_rejected.as_ref().map(|reason| {
        div()
            .id("rejected")
            .role(Role::Alert)
            .flex_none()
            .px(px(14.))
            .py(px(12.))
            .rounded(px(8.))
            .bg(ui.palette.raised)
            .child(ui.state_line(
                Status::Warning,
                ui.ta("settings-rejected", &[("reason", reason)]),
            ))
    });
    let path = model.tilde(&model.environment.config);
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ui.header("section-settings", path, [reload]))
        .children(rejected)
        .child(
            ui.scroll("settings").pb(px(24.)).child(
                div()
                    .flex_none()
                    .flex()
                    .gap_x(px(48.))
                    .gap_y(px(26.))
                    .when(ui.narrow, Styled::flex_col)
                    .child(column(left))
                    .child(column(right)),
            ),
        )
}

/// Label on the left, control on the right.
fn line(ui: &Ui<'_>, selected: bool, label: String, hint: Option<String>, mono: bool) -> Div {
    let palette = ui.palette;
    div()
        .relative()
        .min_h(px(44.))
        .py(px(5.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(palette.line)
        .when(selected, |line| {
            line.bg(palette.tint).child(ui.mark_selected())
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .when(mono, |label| label.font_family(MONO).text_size(px(13.)))
                        .child(label),
                )
                .children(hint.map(|hint| ui.note(hint).text_size(px(12.)))),
        )
}

fn row(ui: &Ui<'_>, row: &SettingsRow, selected: bool) -> Div {
    let settings = &ui.model.preferences;
    match row {
        SettingsRow::Language => {
            let hint = (settings.language == LanguagePreference::Auto).then(|| {
                let name = match ui.model.environment.system_language {
                    Language::De => "lang-de",
                    Language::En => "lang-en",
                };
                ui.ta("settings-auto-language", &[("language", &ui.t(name))])
            });
            let options = LANGUAGES.map(|value| {
                let key = match value {
                    LanguagePreference::Auto => "pref-auto",
                    LanguagePreference::De => "lang-de",
                    LanguagePreference::En => "lang-en",
                };
                ui.segment(
                    format!("language-{key}"),
                    ui.t(key),
                    settings.language == value,
                )
                .on_click(ui.send(Msg::Change(SettingsChange::Language(value))))
            });
            line(ui, selected, ui.t("settings-language"), hint, false)
                .child(ui.segments(options, None))
        }
        SettingsRow::Theme => {
            let hint =
                (settings.theme == ThemePreference::Auto).then(|| ui.t("settings-auto-theme"));
            let options = THEMES.map(|value| {
                let key = match value {
                    ThemePreference::Auto => "pref-auto",
                    ThemePreference::Light => "theme-light",
                    ThemePreference::Dark => "theme-dark",
                };
                ui.segment(format!("theme-{key}"), ui.t(key), settings.theme == value)
                    .on_click(ui.send(Msg::Change(SettingsChange::Theme(value))))
            });
            line(ui, selected, ui.t("settings-theme"), hint, false)
                .child(ui.segments(options, None))
        }
        SettingsRow::Workspace(path) => workspace(ui, row, path, selected),
        SettingsRow::AddWorkspace => div()
            .relative()
            .py(px(10.))
            .px(px(8.))
            .flex()
            .border_t_1()
            .border_color(ui.palette.line)
            .when(selected, |line| {
                line.bg(ui.palette.tint).child(ui.mark_selected())
            })
            .child(
                ui.button(
                    "add-workspace",
                    ui.t("settings-add-workspace"),
                    Some("a"),
                    Kind::Ghost,
                )
                .on_click(ui.send(Msg::AddWorkspace)),
            ),
        SettingsRow::ScanDepth => {
            line(ui, selected, ui.t("settings-scan-depth"), None, false).child(stepper(ui))
        }
        SettingsRow::AutoInstall(kind) => {
            let (key, hint) = match kind {
                AutoInstallKind::BrewFormulae => ("opt-brew-formulae", None),
                AutoInstallKind::BrewCasks => ("opt-brew-casks", None),
                AutoInstallKind::Npm => ("opt-npm", Some(ui.t("opt-npm-hint"))),
            };
            switched(ui, row, ui.t(key), hint, selected)
        }
        SettingsRow::AiSource(provider) => {
            switched(ui, row, ui.t(provider_name(*provider)), None, selected)
        }
        SettingsRow::Insight(insight) => {
            let key = match insight {
                OverviewInsight::Unpushed => "insight-unpushed",
                OverviewInsight::UpdateAttention => "insight-update-attention",
                OverviewInsight::Problems => "insight-problems",
                OverviewInsight::PlanLimits => "insight-plan-limits",
                OverviewInsight::Disk => "insight-disk",
            };
            switched(ui, row, ui.t(key), None, selected)
        }
    }
}

/// Switch that sends the change it stands for.
fn switch(ui: &Ui<'_>, row: &SettingsRow, label: &str) -> Option<Stateful<Div>> {
    let settings = &ui.model.preferences;
    let on = settings_rows::enabled(settings, row)?;
    let change = settings_rows::change(settings, row, 1)?;
    Some(
        ui.switch(
            SharedString::from(format!("switch-{label}")),
            label.to_owned(),
            on,
        )
        .on_click(ui.send(Msg::Change(change))),
    )
}

fn switched(
    ui: &Ui<'_>,
    row: &SettingsRow,
    label: String,
    hint: Option<String>,
    selected: bool,
) -> Div {
    let switch = switch(ui, row, &label);
    line(ui, selected, label, hint, false).children(switch)
}

fn workspace(ui: &Ui<'_>, row: &SettingsRow, path: &WorkspacePath, selected: bool) -> Div {
    let palette = ui.palette;
    let label = ui.model.tilde(path.as_path());
    let missing = ui
        .model
        .workspaces
        .iter()
        .any(|report| report.workspace == *path && report.repos.is_none());
    let hint = missing.then(|| ui.t("ws-unavailable"));
    let remove = div()
        .id(SharedString::from(format!("remove-{label}")))
        .role(Role::Button)
        .aria_label(ui.ta("settings-remove-workspace", &[("path", &label)]))
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |style| style.bg(palette.raised))
        .child(icon_svg("close", 12., palette.soft))
        .on_click(ui.send(Msg::AskRemoveWorkspace(path.clone())));
    let switch = switch(ui, row, &label);
    line(ui, selected, label, hint, true)
        .children(switch)
        .child(remove)
}

fn stepper(ui: &Ui<'_>) -> Div {
    let settings = &ui.model.preferences;
    let step = |id: &'static str, sign: &'static str, step: isize| {
        let button = ui.button(id, sign, None, Kind::Ghost).size(px(30.)).px_0();
        match settings_rows::depth(settings, step) {
            Some(depth) => button.on_click(ui.send(Msg::Change(SettingsChange::ScanDepth(depth)))),
            None => button.opacity(0.4).cursor_default(),
        }
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(step("depth-less", "−", -1))
        .child(
            div()
                .w(px(78.))
                .text_center()
                .text_size(px(13.))
                .child(ui.tc("settings-levels", usize::from(settings.scan.max_depth))),
        )
        .child(step("depth-more", "+", 1))
}
