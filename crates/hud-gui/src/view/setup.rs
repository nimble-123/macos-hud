//! First-run setup, and what the window shows before and instead of it.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, Role, Window, WindowControlArea, div, px,
};

use super::widgets::{DISPLAY, Kind, Kit, MONO, icon_svg, toggled};
use crate::setup::{Setup, SetupMsg, Step};
use crate::status::Status;

/// What the buttons outside the main window do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SetupAction {
    Update(SetupMsg),
    PickFolders,
    Quit,
}

/// Hands an action to the window.
pub(crate) type SetupDispatch = Rc<dyn Fn(SetupAction, &mut Window, &mut App)>;

fn send(
    dispatch: &SetupDispatch,
    action: SetupAction,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let dispatch = Rc::clone(dispatch);
    move |_, window, cx| dispatch(action.clone(), window, cx)
}

fn page(kit: &Kit, body: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(kit.palette.panel)
        .child(
            div()
                .flex_none()
                .h(px(44.))
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .px(px(56.))
                .pt(px(4.))
                .pb(px(28.))
                .flex()
                .flex_col()
                .gap(px(20.))
                .child(icon_svg("mark", 56., kit.palette.focus))
                .children(body),
        )
}

fn title(text: String) -> Div {
    div()
        .font_family(DISPLAY)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(26.))
        .line_height(px(32.))
        .child(text)
}

pub(crate) fn view(kit: &Kit, setup: &Setup, dispatch: &SetupDispatch) -> Div {
    let palette = kit.palette;
    let (number, heading, help) = match setup.step {
        Step::Workspaces => ("1", "setup-workspaces", "setup-workspaces-help"),
        Step::Ai => ("2", "setup-ai", "setup-ai-help"),
    };
    let intro = div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(kit.note(kit.ta("setup-step", &[("step", number)])))
        .child(title(kit.t(heading)))
        .child(
            div()
                .max_w(px(540.))
                .text_color(palette.muted)
                .child(kit.t(help)),
        );
    let choices = match setup.step {
        Step::Workspaces => folders(kit, setup, dispatch),
        Step::Ai => sources(kit, setup, dispatch),
    };
    let error = setup
        .error
        .as_ref()
        .map(|reason| kit.state_line(Status::Warning, reason.clone()).flex_none());
    let back = match setup.step {
        Step::Workspaces => kit
            .button("quit", kit.t("cancel"), Some("Esc"), Kind::Plain)
            .on_click(send(dispatch, SetupAction::Quit)),
        Step::Ai => kit
            .button("back", kit.t("back"), Some("←"), Kind::Ghost)
            .on_click(send(dispatch, SetupAction::Update(SetupMsg::Back))),
    };
    let next = kit
        .button(
            "next",
            kit.t(match setup.step {
                Step::Workspaces => "setup-next",
                Step::Ai => "setup-finish",
            }),
            Some("↵"),
            Kind::Primary,
        )
        .on_click(send(dispatch, SetupAction::Update(SetupMsg::Next)))
        .when(!setup.can_continue(), |button| {
            button.opacity(0.45).cursor_default()
        });
    page(
        kit,
        [
            intro.into_any_element(),
            div()
                .id("setup-choices")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(choices)
                .into_any_element(),
        ]
        .into_iter()
        .chain(error.map(IntoElement::into_any_element))
        .chain([div()
            .flex_none()
            .flex()
            .gap(px(10.))
            .child(back)
            .child(div().flex_1())
            .child(next)
            .into_any_element()]),
    )
}

/// A row with a tick; the digit `number` toggles it, too.
fn choice(
    kit: &Kit,
    number: usize,
    label: String,
    hint: String,
    on: bool,
    mono: bool,
) -> gpui::Stateful<Div> {
    let palette = kit.palette;
    let mark = div()
        .flex_none()
        .size(px(17.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(if on { palette.focus } else { palette.soft })
        .when(on, |mark| {
            mark.bg(palette.focus)
                .child(icon_svg("check", 11., palette.on_focus))
        });
    div()
        .id(("choice", number))
        .role(Role::CheckBox)
        .aria_label(label.clone())
        .aria_toggled(toggled(on))
        .min_h(px(48.))
        .px(px(4.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(palette.line)
        .cursor_pointer()
        .hover(move |style| style.bg(palette.raised))
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .map(|text| {
                    if mono {
                        text.font_family(MONO).text_size(px(13.))
                    } else {
                        text.font_weight(FontWeight::MEDIUM)
                    }
                })
                .child(label),
        )
        .child(kit.note(hint))
        .child(kit.key_hint(number.to_string(), false))
}

fn folders(kit: &Kit, setup: &Setup, dispatch: &SetupDispatch) -> Vec<AnyElement> {
    let pick = div()
        .py(px(12.))
        .flex()
        .border_t_1()
        .border_color(kit.palette.line)
        .child(
            kit.button("pick", kit.t("setup-pick"), Some("a"), Kind::Ghost)
                .on_click(send(dispatch, SetupAction::PickFolders)),
        );
    setup
        .folders
        .iter()
        .enumerate()
        .map(|(index, folder)| {
            let hint = if folder.suggested {
                kit.t("setup-suggested")
            } else {
                String::new()
            };
            choice(
                kit,
                index + 1,
                folder.path.clone(),
                hint,
                folder.chosen,
                true,
            )
            .on_click(send(
                dispatch,
                SetupAction::Update(SetupMsg::ToggleFolder(index)),
            ))
            .into_any_element()
        })
        .chain([pick.into_any_element()])
        .collect()
}

fn sources(kit: &Kit, setup: &Setup, dispatch: &SetupDispatch) -> Vec<AnyElement> {
    ["ai-claude", "ai-codex"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let hint = if setup.found[index] {
                "setup-logs-found"
            } else {
                "setup-logs-missing"
            };
            choice(
                kit,
                index + 1,
                kit.t(name),
                kit.t(hint),
                setup.sources[index],
                false,
            )
            .on_click(send(
                dispatch,
                SetupAction::Update(SetupMsg::ToggleSource(index)),
            ))
            .into_any_element()
        })
        .collect()
}

/// While the agents start.
pub(crate) fn starting(kit: &Kit) -> Div {
    page(
        kit,
        [div()
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(17.))
            .text_color(kit.palette.muted)
            .child(kit.spinner(16.))
            .child(kit.t("starting"))
            .into_any_element()],
    )
}

/// hud cannot run, for example because the config file is not valid.
pub(crate) fn failed(kit: &Kit, reason: &str, dispatch: &SetupDispatch) -> Div {
    page(
        kit,
        [
            title(kit.t("failed-title")).into_any_element(),
            kit.state_line(Status::Warning, reason.to_owned())
                .into_any_element(),
            kit.note(kit.t("failed-help")).into_any_element(),
            div()
                .flex()
                .child(
                    kit.button("quit", kit.t("quit"), Some("q"), Kind::Ghost)
                        .on_click(send(dispatch, SetupAction::Quit)),
                )
                .into_any_element(),
        ],
    )
}
