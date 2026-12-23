//! Dialogs above the window: confirmations and the list of keys.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Role, Stateful, div, px};
use hud_application::usecases::updates::target_source;
use hud_domain::update::{InstallTarget, SourceId, VersionBump};

use super::Ui;
use super::updates::{command_preview, target_name};
use super::widgets::{DISPLAY, Fact, Kind, MONO};
use crate::model::Dialog;
use crate::overview::source_name;
use crate::status::Status;
use crate::update::Msg;

pub(crate) fn view(ui: &Ui<'_>) -> Option<Div> {
    let dialog = match ui.model.dialog.as_ref()? {
        Dialog::Install(target) => install(ui, target),
        Dialog::InstallAll(targets) => install_all(ui, targets),
        Dialog::Everything { repos, targets } => everything(ui, repos.len(), targets),
        Dialog::Telemetry => telemetry(ui),
        Dialog::RemoveWorkspace(path) => remove(ui, ui.model.tilde(path.as_path())),
        Dialog::Quit => quit(ui),
        Dialog::Help => help(ui),
    };
    Some(
        div()
            .absolute()
            .inset_0()
            .p(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .bg(ui.palette.scrim)
            .occlude()
            .child(dialog),
    )
}

/// Frame of a dialog with its buttons at the bottom right.
fn frame(
    ui: &Ui<'_>,
    title: &str,
    width: f32,
    body: impl IntoIterator<Item = AnyElement>,
    buttons: impl IntoIterator<Item = Stateful<Div>>,
) -> Stateful<Div> {
    let title = ui.t(title);
    div()
        .id("dialog")
        .role(Role::Dialog)
        .aria_label(title.clone())
        .w(px(width))
        .max_w_full()
        .max_h_full()
        .p(px(24.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .rounded(px(12.))
        .bg(ui.palette.raised)
        .border_1()
        .border_color(ui.palette.focus)
        .child(
            div()
                .flex_none()
                .font_family(DISPLAY)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(20.))
                .child(title),
        )
        .child(
            div()
                .id("dialog-body")
                .flex_shrink(1.)
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(16.))
                .children(body),
        )
        .child(
            div()
                .flex_none()
                .pt(px(4.))
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(10.))
                .children(buttons),
        )
}

/// Cancel and the action the dialog asks about.
fn buttons(ui: &Ui<'_>, confirm: &str) -> [Stateful<Div>; 2] {
    [
        ui.button("cancel", ui.t("cancel"), Some("Esc"), Kind::Ghost)
            .on_click(ui.send(Msg::Cancel)),
        ui.button("confirm", ui.t(confirm), Some("↵"), Kind::Primary)
            .on_click(ui.send(Msg::Accept)),
    ]
}

fn paragraph(ui: &Ui<'_>, text: String) -> AnyElement {
    div()
        .text_color(ui.palette.muted)
        .child(text)
        .into_any_element()
}

fn install(ui: &Ui<'_>, target: &InstallTarget) -> Stateful<Div> {
    let mut facts = vec![Fact::new(ui.t("col-package"), target_name(ui, target))];
    let mut major = None;
    if let InstallTarget::Package(candidate) = target {
        let versions = format!("{} → {}", candidate.current, candidate.latest);
        facts.push(Fact::mono(ui.t("col-version"), versions));
        major = (candidate.bump() == VersionBump::Major)
            .then(|| ui.state_line(Status::Caution, ui.t("confirm-major")));
    }
    let body = [
        Some(ui.facts(facts)),
        Some(ui.code(command_preview(target))),
        major,
    ];
    frame(
        ui,
        "confirm-title",
        480.,
        body.into_iter()
            .flatten()
            .map(IntoElement::into_any_element),
        buttons(ui, "install"),
    )
}

/// How many packages each source installs.
fn package_facts(ui: &Ui<'_>, targets: &[InstallTarget]) -> Vec<Fact> {
    [SourceId::Homebrew, SourceId::Npm, SourceId::Skills]
        .into_iter()
        .filter_map(|source| {
            let count = targets
                .iter()
                .filter(|target| target_source(target) == source)
                .count();
            (count > 0).then(|| {
                let text = match source {
                    SourceId::Homebrew | SourceId::Npm => ui.tc("confirm-packages", count),
                    SourceId::Skills => ui.t("confirm-skills"),
                };
                Fact::new(ui.t(source_name(source)), text)
            })
        })
        .collect()
}

/// Names the major updates, if there are any.
fn major_line(ui: &Ui<'_>, targets: &[InstallTarget]) -> Option<AnyElement> {
    let names: Vec<String> = targets
        .iter()
        .filter_map(|target| match target {
            InstallTarget::Package(candidate) if candidate.bump() == VersionBump::Major => {
                Some(candidate.name.to_string())
            }
            InstallTarget::Package(_) | InstallTarget::AllSkills => None,
        })
        .collect();
    (!names.is_empty()).then(|| {
        ui.state_line(
            Status::Caution,
            ui.ta("confirm-all-major", &[("names", &names.join(", "))]),
        )
        .into_any_element()
    })
}

fn install_all(ui: &Ui<'_>, targets: &[InstallTarget]) -> Stateful<Div> {
    let facts = ui.facts(package_facts(ui, targets)).into_any_element();
    let body = [Some(facts), major_line(ui, targets)];
    frame(
        ui,
        "confirm-all-title",
        480.,
        body.into_iter().flatten(),
        buttons(ui, "install-all"),
    )
}

fn everything(ui: &Ui<'_>, repos: usize, targets: &[InstallTarget]) -> Stateful<Div> {
    let mut facts = Vec::new();
    if repos > 0 {
        facts.push(Fact::new(
            ui.t("ws-repos"),
            ui.tc("confirm-fast-forwards", repos),
        ));
    }
    facts.extend(package_facts(ui, targets));
    let body = [
        Some(ui.facts(facts).into_any_element()),
        major_line(ui, targets),
        Some(paragraph(ui, ui.t("confirm-everything-note"))),
    ];
    frame(
        ui,
        "confirm-everything-title",
        480.,
        body.into_iter().flatten(),
        buttons(ui, "confirm-everything"),
    )
}

fn telemetry(ui: &Ui<'_>) -> Stateful<Div> {
    let entries = ui.model.telemetry.as_ref().map_or_default(|status| {
        status
            .entries
            .iter()
            .map(|(key, value)| format!("\"{key}\": \"{value}\""))
            .collect::<Vec<_>>()
            .join("\n")
    });
    frame(
        ui,
        "telemetry-dialog-title",
        560.,
        [
            paragraph(ui, ui.t("telemetry-dialog-body")),
            ui.code(entries).into_any_element(),
            paragraph(ui, ui.t("telemetry-dialog-note")),
        ],
        buttons(ui, "telemetry-dialog-write"),
    )
}

fn remove(ui: &Ui<'_>, path: String) -> Stateful<Div> {
    frame(
        ui,
        "remove-title",
        440.,
        [
            div()
                .font_family(MONO)
                .text_size(px(13.))
                .child(path)
                .into_any_element(),
            paragraph(ui, ui.t("remove-body")),
        ],
        buttons(ui, "remove"),
    )
}

fn quit(ui: &Ui<'_>) -> Stateful<Div> {
    let jobs = &ui.model.jobs;
    let names: Vec<String> = jobs
        .values()
        .map(|job| target_name(ui, &job.target))
        .collect();
    let running = format!(
        "{}: {}",
        ui.tc("quit-running", jobs.len()),
        names.join(", ")
    );
    frame(
        ui,
        "quit-title",
        580.,
        [
            paragraph(ui, running),
            ui.state_line(Status::Caution, ui.t("quit-cancel-warning"))
                .into_any_element(),
        ],
        [
            ui.button("cancel", ui.t("back"), Some("Esc"), Kind::Plain)
                .on_click(ui.send(Msg::Cancel)),
            ui.button("quit-cancel", ui.t("quit-cancel"), Some("a"), Kind::Ghost)
                .on_click(ui.send(Msg::QuitNow)),
            ui.button("confirm", ui.t("quit-wait"), Some("↵"), Kind::Primary)
                .on_click(ui.send(Msg::Accept)),
        ],
    )
}

/// Keys and what they do.
type Keys = &'static [(&'static [&'static str], &'static str)];

const WORKSPACE_KEYS: Keys = &[
    (&["↑", "↓"], "help-select"),
    (&["←", "→"], "help-fold"),
    (&["f", "↵"], "help-fast-forward"),
    (&["v"], "help-scope"),
    (&["s"], "help-sort"),
];
const UPDATE_KEYS: Keys = &[(&["u", "↵"], "help-install"), (&["a"], "help-install-all")];
const OTHER_KEYS: Keys = &[
    (&["a"], "help-everything"),
    (&["←", "→"], "help-period"),
    (&["t"], "help-telemetry"),
    (&["f"], "help-filter"),
    (&["↵"], "help-details"),
];
const EVERYWHERE_KEYS: Keys = &[
    (&["⌘1", "–", "⌘6"], "help-section"),
    (&["Tab", "⇧Tab"], "help-next-section"),
    (&["r", "⌘R"], "help-refresh"),
    (&["/", "⌘F"], "help-search"),
    (&["⌘,"], "section-settings"),
    (&["?"], "help-help"),
    (&["Esc"], "help-escape"),
    (&["q", "⌘Q"], "help-quit"),
];

fn help(ui: &Ui<'_>) -> Stateful<Div> {
    let keys = |title: String, keys: Keys| {
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(ui.heading(title, ""))
            .children(keys.iter().map(|(names, text)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.))
                    .text_size(px(13.))
                    .child(
                        div()
                            .flex_none()
                            .w(px(92.))
                            .flex()
                            .gap(px(4.))
                            .children(names.iter().map(|name| ui.key_hint(*name, false))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(ui.palette.muted)
                            .child(ui.t(text)),
                    )
            }))
    };
    let column = |groups: [Div; 2]| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(groups)
    };
    let columns = div()
        .flex()
        .gap_x(px(32.))
        .gap_y(px(20.))
        .when(ui.narrow, Styled::flex_col)
        .child(column([
            keys(ui.t("section-workspaces"), WORKSPACE_KEYS),
            keys(ui.t("section-updates"), UPDATE_KEYS),
        ]))
        .child(column([
            keys(ui.t("help-everywhere"), EVERYWHERE_KEYS),
            keys(ui.t("help-other"), OTHER_KEYS),
        ]));
    frame(
        ui,
        "help-title",
        780.,
        [columns.into_any_element()],
        [ui.button("cancel", ui.t("close"), Some("Esc"), Kind::Ghost)
            .on_click(ui.send(Msg::Cancel))],
    )
}
