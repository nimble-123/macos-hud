//! Which key does what. Menu shortcuts with ⌘ live in [`crate::menu`].

use crate::model::{Dialog, Model, Section};
use crate::update::Msg;

/// A key press, independent of GPUI.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Key<'a> {
    /// Name such as `enter`, `escape`, `up`, or the character on the key.
    pub(crate) name: &'a str,
    /// The text the key types, if any.
    pub(crate) text: Option<&'a str>,
    pub(crate) shift: bool,
    /// ⌘ or ⌃ is held; such keys belong to the menu.
    pub(crate) command: bool,
}

/// Lines moved by Page Up and Page Down.
const PAGE: isize = 12;
/// Far enough to reach either end.
const END: isize = 100_000;

/// The message for a key press; `None` when the key does nothing here.
pub(crate) fn message(model: &Model, key: Key<'_>) -> Option<Msg> {
    if key.command {
        return None;
    }
    if let Some(dialog) = &model.dialog {
        return in_dialog(dialog, key);
    }
    let searching = match model.section {
        Section::Workspaces => model.repos.searching,
        Section::Log => model.log.searching,
        Section::Overview | Section::Updates | Section::Ai | Section::Settings => false,
    };
    if searching && let Some(msg) = in_search(key) {
        return Some(msg);
    }
    match key.name {
        "up" => return Some(Msg::Step(-1)),
        "down" => return Some(Msg::Step(1)),
        "enter" => return Some(Msg::Accept),
        "escape" => return Some(Msg::Cancel),
        "tab" => return Some(Msg::StepSection(if key.shift { -1 } else { 1 })),
        _ => {}
    }
    if searching {
        return None;
    }
    in_section(model, key).or_else(|| anywhere(key))
}

/// A dialog takes every key: Enter confirms, Esc closes.
fn in_dialog(dialog: &Dialog, key: Key<'_>) -> Option<Msg> {
    match (key.name, key.text) {
        ("enter", _) => Some(Msg::Accept),
        ("escape", _) => Some(Msg::Cancel),
        (_, Some("a")) if *dialog == Dialog::Quit => Some(Msg::QuitNow),
        (_, Some("?")) if *dialog == Dialog::Help => Some(Msg::Cancel),
        _ => None,
    }
}

/// The search filters while typing.
fn in_search(key: Key<'_>) -> Option<Msg> {
    match key.name {
        "backspace" => Some(Msg::Erase),
        "enter" | "escape" | "tab" | "up" | "down" | "left" | "right" | "delete" => None,
        _ => key
            .text
            .filter(|text| !text.chars().any(char::is_control))
            .map(|text| Msg::Type(text.to_owned())),
    }
}

fn in_section(model: &Model, key: Key<'_>) -> Option<Msg> {
    let text = key.text.unwrap_or_default();
    match model.section {
        Section::Overview => match (key.name, text) {
            (_, "a") => Some(Msg::AskEverything),
            _ => scroll(key),
        },
        Section::Workspaces => match (key.name, text) {
            ("left", _) => Some(Msg::Leave),
            ("right", _) => Some(Msg::Enter),
            (_, "f") => Some(Msg::FastForwardSelected),
            (_, "v") => Some(Msg::ShowAllRepos(!model.repos.all)),
            (_, "s") => Some(Msg::SortByStatus(!model.repos.by_status)),
            (_, "/") => Some(Msg::StartSearch),
            _ => None,
        },
        Section::Updates => match text {
            "u" => Some(Msg::AskInstallSelected),
            "a" => Some(Msg::AskInstallAll),
            _ => None,
        },
        Section::Ai => match (key.name, text) {
            ("left", _) => Some(Msg::StepPeriod(-1)),
            ("right", _) => Some(Msg::StepPeriod(1)),
            (_, "t") => Some(Msg::AskTelemetry),
            _ => scroll(key),
        },
        Section::Log => match text {
            "f" => Some(Msg::FilterLog(model.log.filter.next())),
            "/" => Some(Msg::StartSearch),
            _ => None,
        },
        Section::Settings => match (key.name, text) {
            ("left", _) => Some(Msg::StepSetting(-1)),
            ("right" | "space", _) => Some(Msg::StepSetting(1)),
            ("backspace" | "delete", _) | (_, "d") => Some(Msg::AskRemoveSelected),
            (_, "a") => Some(Msg::AddWorkspace),
            _ => None,
        },
    }
}

fn scroll(key: Key<'_>) -> Option<Msg> {
    match key.name {
        "pageup" => Some(Msg::Step(-PAGE)),
        "pagedown" | "space" => Some(Msg::Step(PAGE)),
        "home" => Some(Msg::Step(-END)),
        "end" => Some(Msg::Step(END)),
        _ => None,
    }
}

fn anywhere(key: Key<'_>) -> Option<Msg> {
    match key.text.unwrap_or_default() {
        "r" => Some(Msg::Refresh),
        "q" => Some(Msg::Quit),
        "?" => Some(Msg::ShowHelp),
        _ => None,
    }
}
