//! Updates: packages per source and the details of the selected one.

use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, Role, SharedString, div, px, relative};
use hud_application::ports::updates::{Availability, DownloadProgress, SourceCheck, UpdateError};
use hud_application::usecases::updates::{JobState, SourceReport};
use hud_domain::update::{InstallTarget, PackageKind, SourceId, UpdateCandidate, VersionBump};

use super::Ui;
use super::widgets::{Fact, Kind, MONO};
use crate::format;
use crate::log;
use crate::overview::source_name;
use crate::status::{self, Status};
use crate::update::Msg;

pub(crate) fn view(ui: &Ui<'_>) -> Div {
    let model = ui.model;
    let note = if model.checking_updates {
        ui.t("checking-updates")
    } else {
        model.last_check.map_or_default(|at| {
            let ago = format::ago(model.seconds_since(at), ui.language);
            ui.ta("updates-checked", &[("ago", &ago)])
        })
    };
    let all = (!model.installable().is_empty()).then(|| {
        ui.button(
            "install-all",
            ui.t("updates-install-all"),
            Some("a"),
            Kind::Ghost,
        )
        .on_click(ui.send(Msg::AskInstallAll))
        .into_any_element()
    });
    let check = ui
        .button("check", ui.t("check"), Some("r"), Kind::Ghost)
        .on_click(ui.send(Msg::Refresh))
        .into_any_element();
    let mut index = 0;
    let sources: Vec<Div> = model
        .updates
        .iter()
        .map(|report| source(ui, report, &mut index))
        .collect();
    let list = if sources.is_empty() {
        vec![ui.note(ui.t("checking-updates"))]
    } else {
        sources
    };
    let rows = model.update_rows();
    let details = rows
        .get(model.update_selected)
        .map(|target| inspector(ui, target));
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(ui.header(
            "section-updates",
            note,
            [Some(check), all].into_iter().flatten(),
        ))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .pb(px(24.))
                .flex()
                .gap(px(20.))
                .when(ui.narrow, Styled::flex_col)
                .child(ui.scroll("updates").min_w_0().gap(px(22.)).children(list))
                .children(details.map(|details| {
                    div()
                        .id("update-details")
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
                })),
        )
}

/// One source; `index` counts the selectable rows across all of them.
fn source(ui: &Ui<'_>, report: &SourceReport, index: &mut usize) -> Div {
    let version = match &report.availability {
        Availability::Available(version) => version.clone(),
        Availability::Missing | Availability::Broken(_) => String::new(),
    };
    let known = report
        .check
        .as_ref()
        .and_then(|check| check.as_ref().ok())
        .filter(|check| check.updates_known && !check.candidates.is_empty());
    let count = known.map(|check| ui.tc("updates-count", check.candidates.len()));
    let note = [Some(version), count]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let section = div().flex_none().flex().flex_col().child(
        div()
            .px(px(10.))
            .pb(px(8.))
            .child(ui.heading(ui.t(source_name(report.source)), note)),
    );
    match (&report.availability, &report.check) {
        (Availability::Missing, _) => section.child(missing(ui, report.source)),
        (Availability::Broken(message), _) => section.child(boxed(ui).child(ui.state_line(
            Status::Warning,
            ui.ta("src-broken", &[("message", message)]),
        ))),
        (Availability::Available(_), None) => {
            section.child(boxed(ui).child(ui.note(ui.t("src-checking"))))
        }
        (Availability::Available(_), Some(Err(error))) => {
            section.child(boxed(ui).child(ui.state_line(Status::Warning, check_error(ui, error))))
        }
        (Availability::Available(_), Some(Ok(check))) => {
            if check.updates_known {
                section.children(packages(ui, check, index))
            } else {
                section.child(skills(ui, check, index))
            }
        }
    }
}

fn boxed(ui: &Ui<'_>) -> Div {
    div()
        .mx(px(10.))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .border_t_1()
        .border_color(ui.palette.line)
}

fn check_error(ui: &Ui<'_>, error: &UpdateError) -> String {
    match error {
        UpdateError::TimedOut(_) => ui.t("outcome-timed-out"),
        UpdateError::Cancelled(_) => ui.t("outcome-cancelled"),
        UpdateError::Missing(_)
        | UpdateError::Failed { .. }
        | UpdateError::Unparsable { .. }
        | UpdateError::WrongTarget(_) => ui.ta("src-broken", &[("message", &error.to_string())]),
    }
}

fn missing(ui: &Ui<'_>, source: SourceId) -> Div {
    let (program, key) = match source {
        SourceId::Homebrew => ("brew", "brew"),
        SourceId::Npm => ("npm", "npm"),
        SourceId::Skills => ("npx", "npm"),
    };
    let args = [("program", program), ("key", key)];
    boxed(ui)
        .child(ui.state_line(Status::Warning, ui.ta("src-missing", &args)))
        .child(
            div()
                .pl(px(21.))
                .text_size(px(13.))
                .text_color(ui.palette.muted)
                .child(ui.ta("src-missing-hint", &args)),
        )
}

/// Table columns: package, version, note, button.
const COLUMNS: [f32; 4] = [0.29, 0.27, 0.24, 0.2];

fn cell(column: usize) -> Div {
    div()
        .flex_basis(relative(COLUMNS[column]))
        .flex_shrink(1.)
        .min_w_0()
        .px(px(10.))
}

fn packages(ui: &Ui<'_>, check: &SourceCheck, index: &mut usize) -> Vec<AnyElement> {
    let palette = ui.palette;
    if check.candidates.is_empty() {
        return vec![
            boxed(ui)
                .child(ui.note(ui.t("src-up-to-date")))
                .into_any_element(),
        ];
    }
    let head = div()
        .pb(px(7.))
        .flex()
        .border_b_1()
        .border_color(palette.line)
        .text_size(px(12.))
        .text_color(palette.soft)
        .child(cell(0).child(ui.t("col-package")))
        .child(cell(1).child(ui.t("col-version")))
        .child(cell(2).child(ui.t("col-note")))
        .child(cell(3));
    let mut rows = vec![head.into_any_element()];
    for candidate in &check.candidates {
        rows.push(package(ui, candidate, *index).into_any_element());
        *index += 1;
    }
    rows
}

/// Status, short text and whether an installation can be started.
fn package_state(ui: &Ui<'_>, target: &InstallTarget) -> (Status, String) {
    if let Some(job) = ui.model.job_for(target) {
        return status::of_job(&job.state, ui.language);
    }
    let InstallTarget::Package(candidate) = target else {
        return (Status::Neutral, String::new());
    };
    if candidate.pinned {
        (Status::Neutral, ui.t("pinned"))
    } else if candidate.bump() == VersionBump::Major {
        (Status::Caution, ui.t("bump-major"))
    } else {
        (Status::Advisory, String::new())
    }
}

/// The tool works on `target` now.
fn is_active(ui: &Ui<'_>, target: &InstallTarget) -> bool {
    ui.model.job_for(target).is_some_and(|job| match job.state {
        JobState::Running | JobState::Downloading(_) | JobState::Installing => true,
        JobState::Queued
        | JobState::Downloaded
        | JobState::Succeeded
        | JobState::NeedsInteraction
        | JobState::Denied(_)
        | JobState::Failed(_)
        | JobState::TimedOut
        | JobState::Cancelled => false,
    })
}

/// How far the download of `target` is, while it runs.
fn download(ui: &Ui<'_>, target: &InstallTarget) -> Option<DownloadProgress> {
    match ui.model.job_for(target)?.state {
        JobState::Downloading(progress) => Some(progress),
        _ => None,
    }
}

/// Bar of a running download; nothing while its size is unknown.
fn download_bar(ui: &Ui<'_>, progress: DownloadProgress) -> Option<Div> {
    let percent = progress.percent()?;
    let color = ui.palette.status(Status::Advisory);
    Some(ui.bar(u16::from(percent) * 10, color, 6.))
}

/// `61,2 / 136,0 MB`, without a known size only what has arrived.
fn download_size(ui: &Ui<'_>, progress: DownloadProgress) -> String {
    let fetched = format::megabytes(progress.fetched, ui.language);
    match progress.total {
        Some(total) => format!("{fetched} / {} MB", format::megabytes(total, ui.language)),
        None => format!("{fetched} MB"),
    }
}

fn install_label(ui: &Ui<'_>, target: &InstallTarget) -> String {
    let failed = ui
        .model
        .job_for(target)
        .is_some_and(|job| job.state.is_finished() && job.state != JobState::Succeeded);
    ui.t(if failed {
        "install-again"
    } else {
        "install-ask"
    })
}

/// Done jobs need no button, neither do pinned packages.
fn offers_install(ui: &Ui<'_>, target: &InstallTarget) -> bool {
    let blocked = ui
        .model
        .job_for(target)
        .is_some_and(|job| matches!(job.state, JobState::Succeeded | JobState::NeedsInteraction));
    ui.model.can_install(target) && !blocked
}

fn package(ui: &Ui<'_>, candidate: &UpdateCandidate, index: usize) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    let target = InstallTarget::Package(candidate.clone());
    let selected = ui.model.update_selected == index;
    let (status, note) = package_state(ui, &target);
    let versions = format!("{} → {}", candidate.current, candidate.latest);
    let quiet = status == Status::Neutral;
    let name = SharedString::from(candidate.name.to_string());
    let button = offers_install(ui, &target).then(|| {
        let kind = if selected { Kind::Ghost } else { Kind::Plain };
        ui.button(
            format!("install-{index}"),
            install_label(ui, &target),
            None,
            kind,
        )
        .h(px(28.))
        .px(px(9.))
        .on_click(ui.send(Msg::AskInstall(target.clone())))
    });
    div()
        .id(SharedString::from(format!("package-{index}")))
        .role(Role::ListBoxOption)
        .aria_label(format!("{name}, {versions}, {note}"))
        .aria_selected(selected)
        .relative()
        .min_h(px(38.))
        .flex()
        .items_center()
        .border_b_1()
        .border_color(palette.line)
        .text_size(px(13.))
        .cursor_pointer()
        .map(|row| {
            if selected {
                row.bg(palette.tint).child(ui.mark_selected())
            } else {
                row.hover(move |style| style.bg(palette.raised))
            }
        })
        .child(
            cell(0)
                .flex()
                .items_center()
                .gap(px(9.))
                .child(if is_active(ui, &target) {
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
                        .child(name),
                ),
        )
        .child(
            cell(1)
                .truncate()
                .font_family(MONO)
                .text_size(px(12.))
                .text_color(palette.muted)
                .child(versions),
        )
        .child(
            cell(2)
                .truncate()
                .text_color(if quiet {
                    palette.soft
                } else {
                    palette.status(status)
                })
                .child(note),
        )
        .child(
            cell(3)
                .flex()
                .items_center()
                .justify_end()
                .children(button)
                .children(download(ui, &target).and_then(|progress| download_bar(ui, progress))),
        )
        .on_click(ui.send(Msg::SelectUpdate(index)))
}

fn skills(ui: &Ui<'_>, check: &SourceCheck, index: &mut usize) -> gpui::Stateful<Div> {
    let palette = ui.palette;
    let row = *index;
    *index += 1;
    let target = InstallTarget::AllSkills;
    let selected = ui.model.update_selected == row;
    let job = ui.model.job_for(&target).is_some();
    let (status, state) = package_state(ui, &target);
    let installed = ui.tc("src-skills-installed", check.installed.len());
    div()
        .id("skills")
        .role(Role::ListBoxOption)
        .aria_label(installed.clone())
        .aria_selected(selected)
        .relative()
        .min_h(px(46.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(9.))
        .border_t_1()
        .border_color(palette.line)
        .text_size(px(13.))
        .cursor_pointer()
        .map(|row| {
            if selected {
                row.bg(palette.tint).child(ui.mark_selected())
            } else {
                row.hover(move |style| style.bg(palette.raised))
            }
        })
        .child(if is_active(ui, &target) {
            ui.spinner(13.)
        } else {
            ui.symbol(status, 12.)
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(palette.muted)
                .child(installed),
        )
        .children(job.then(|| div().text_color(palette.status(status)).child(state)))
        .children(offers_install(ui, &target).then(|| {
            ui.button("install-skills", ui.t("src-update-all"), None, Kind::Ghost)
                .h(px(28.))
                .on_click(ui.send(Msg::AskInstall(target.clone())))
        }))
        .on_click(ui.send(Msg::SelectUpdate(row)))
}

/// Name of what is installed.
pub(crate) fn target_name(ui: &Ui<'_>, target: &InstallTarget) -> String {
    match target {
        InstallTarget::Package(candidate) => candidate.name.to_string(),
        InstallTarget::AllSkills => ui.t("src-skills"),
    }
}

/// The command hud runs, for display only.
pub(crate) fn command_preview(target: &InstallTarget) -> String {
    match target {
        InstallTarget::Package(candidate) => match candidate.kind {
            PackageKind::Formula => format!("brew upgrade {}", candidate.name),
            PackageKind::Cask => format!("brew upgrade --cask {}", candidate.name),
            PackageKind::NpmGlobal => format!(
                "npm install --global {}@{}",
                candidate.name, candidate.latest
            ),
            PackageKind::Skill => format!("npx skills update --global {}", candidate.name),
        },
        InstallTarget::AllSkills => "npx skills update --global --yes".to_owned(),
    }
}

fn kind_name(target: &InstallTarget) -> &'static str {
    match target {
        InstallTarget::Package(candidate) => match candidate.kind {
            PackageKind::Formula => "kind-formula",
            PackageKind::Cask => "kind-cask",
            PackageKind::NpmGlobal => "kind-npm",
            PackageKind::Skill => "kind-skill",
        },
        InstallTarget::AllSkills => "kind-skills",
    }
}

/// Whether this kind of package is installed automatically.
fn is_automatic(ui: &Ui<'_>, target: &InstallTarget) -> bool {
    let auto = ui.model.preferences.auto_install;
    match target {
        InstallTarget::Package(candidate) => match candidate.kind {
            PackageKind::Formula => auto.brew_formulae,
            PackageKind::Cask => auto.brew_casks,
            PackageKind::NpmGlobal => auto.npm && candidate.bump() != VersionBump::Major,
            PackageKind::Skill => false,
        },
        InstallTarget::AllSkills => false,
    }
}

fn inspector(ui: &Ui<'_>, target: &InstallTarget) -> Div {
    let job = ui.model.job_for(target);
    let (status, text) = package_state(ui, target);
    let major = matches!(target, InstallTarget::Package(c) if c.bump() == VersionBump::Major);
    let line = match (job, major) {
        (None, true) => Some(ui.state_line(Status::Caution, ui.t("confirm-major"))),
        (None, false) if text.is_empty() => None,
        (Some(_), _) | (None, false) => Some(ui.state_line(status, text)),
    };
    let failure = job.and_then(|job| match &job.state {
        JobState::Failed(message) => Some(message.trim().to_owned()),
        _ => None,
    });
    let hint = job
        .filter(|job| job.state == JobState::NeedsInteraction)
        .map(|_| ui.note(ui.t("job-password-hint")));
    let button = offers_install(ui, target).then(|| {
        ui.button(
            "install",
            install_label(ui, target),
            Some("u"),
            Kind::Primary,
        )
        .w_full()
        .on_click(ui.send(Msg::AskInstall(target.clone())))
    });
    let mut facts = Vec::new();
    if let InstallTarget::Package(candidate) = target {
        facts.push(Fact::mono(
            ui.t("update-installed"),
            candidate.current.to_string(),
        ));
        facts.push(Fact::mono(
            ui.t("update-available"),
            candidate.latest.to_string(),
        ));
    }
    let automatic = is_automatic(ui, target);
    facts.push(Fact::new(
        ui.t("update-automatic"),
        ui.t(if automatic { "switch-on" } else { "switch-off" }),
    ));
    let loading = download(ui, target).map(|progress| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(download_bar(ui, progress))
            .child(ui.note(download_size(ui, progress)))
    });
    ui.inspector(target_name(ui, target), ui.t(kind_name(target)), false)
        .children(line)
        .children(loading)
        .children(hint)
        .children(button)
        .child(ui.facts(facts))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(ui.note(ui.t("update-command")))
                .child(ui.code(command_preview(target))),
        )
        .children(failure.filter(|text| !text.is_empty()).map(|text| {
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(ui.note(ui.t("log-output")))
                .child(ui.code(log::tail(&text)))
        }))
}
