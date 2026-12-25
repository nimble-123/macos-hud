//! Building blocks shared by all views (`docs/DESIGN.md` §8).

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, Role, SharedString, Stateful, Svg,
    TimedTransformation, Toggled, Transformation, Window, div, px, relative, svg,
};

use crate::i18n::{Language, Texts as _};
use crate::status::Status;
use crate::theme::Palette;

pub(crate) const SANS: &str = "IBM Plex Sans";
pub(crate) const MONO: &str = "IBM Plex Mono";
/// Titles and large figures.
pub(crate) const DISPLAY: &str = "Chakra Petch";

/// How prominent a button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The one main action of a view or dialog.
    Primary,
    Ghost,
    Plain,
}

/// Colours and language, all a widget needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Kit {
    pub(crate) palette: Palette,
    pub(crate) language: Language,
}

impl Kit {
    pub(crate) fn t(&self, message: &str) -> String {
        self.language.t(message)
    }

    pub(crate) fn ta(&self, message: &str, args: &[(&'static str, &str)]) -> String {
        self.language.ta(message, args)
    }

    pub(crate) fn tc(&self, message: &str, count: usize) -> String {
        self.language.tc(message, count)
    }

    /// Shape and colour both tell the status.
    pub(crate) fn symbol(&self, status: Status, size: f32) -> Svg {
        let icon = match status {
            Status::Neutral => "neutral",
            Status::Ok => "ok",
            Status::Advisory => "advisory",
            Status::Caution => "caution",
            Status::Warning => "warning",
        };
        icon_svg(icon, size, self.palette.status(status))
    }

    pub(crate) fn spinner(&self, size: f32) -> Svg {
        icon_svg("spinner", size, self.palette.status(Status::Advisory)).with_timed_transformation(
            TimedTransformation::rotation(
                Duration::from_millis(900),
                Transformation::rotate(gpui::radians(0.)),
            ),
        )
    }

    /// Open or closed triangle in front of a group.
    pub(crate) fn fold(&self, open: bool) -> Svg {
        let icon = if open { "unfolded" } else { "folded" };
        icon_svg(icon, 10., self.palette.soft)
    }

    pub(crate) fn key_hint(&self, key: impl Into<SharedString>, on_focus: bool) -> Div {
        let (text, border) = if on_focus {
            (self.palette.on_focus, self.palette.on_focus)
        } else {
            (self.palette.soft, self.palette.rule)
        };
        div()
            .flex_none()
            .flex()
            .justify_center()
            .min_w(px(18.))
            .px(px(4.))
            .rounded(px(4.))
            .border_1()
            .border_color(border)
            .font_family(MONO)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(11.))
            .line_height(px(15.))
            .text_color(text)
            .child(key.into())
    }

    /// A button; the caller adds `on_click`.
    pub(crate) fn button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        key: Option<&'static str>,
        kind: Kind,
    ) -> Stateful<Div> {
        let label = label.into();
        let palette = self.palette;
        let base = div()
            .id(id.into())
            .role(Role::Button)
            .aria_label(label.clone())
            .flex_none()
            .h(px(34.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(px(7.))
            .border_1()
            .cursor_pointer()
            .text_size(px(13.))
            .whitespace_nowrap();
        let base = match kind {
            Kind::Primary => base
                .bg(palette.focus)
                .border_color(palette.focus)
                .text_color(palette.on_focus)
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|style| style.opacity(0.9)),
            Kind::Ghost => base
                .bg(palette.raised)
                .border_color(palette.rule)
                .text_color(palette.ink)
                .font_weight(FontWeight::MEDIUM)
                .hover(move |style| style.border_color(palette.soft)),
            Kind::Plain => base
                .border_color(gpui::transparent_black())
                .text_color(palette.muted)
                .font_weight(FontWeight::MEDIUM)
                .hover(move |style| style.text_color(palette.ink)),
        };
        base.child(label)
            .children(key.map(|key| self.key_hint(key, kind == Kind::Primary)))
    }

    /// One option of a [`segments`] control; the caller adds `on_click`.
    pub(crate) fn segment(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        active: bool,
    ) -> Stateful<Div> {
        let label = label.into();
        let ink = self.palette.ink;
        div()
            .id(id.into())
            .role(Role::RadioButton)
            .aria_label(label.clone())
            .aria_toggled(toggled(active))
            .flex_none()
            .h(px(28.))
            .px(px(11.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .cursor_pointer()
            .text_size(px(13.))
            .whitespace_nowrap()
            .map(|segment| {
                if active {
                    segment
                        .bg(self.palette.tint)
                        .text_color(self.palette.focus)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    segment
                        .text_color(self.palette.muted)
                        .hover(move |style| style.text_color(ink))
                }
            })
            .child(label)
    }

    /// Frame around segments, with the key that moves to the next one.
    pub(crate) fn segments(
        &self,
        options: impl IntoIterator<Item = Stateful<Div>>,
        key: Option<&'static str>,
    ) -> Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(7.))
            .border_1()
            .border_color(self.palette.rule)
            .children(options)
            .children(key.map(|key| div().pl(px(3.)).pr(px(5.)).child(self.key_hint(key, false))))
    }

    /// Switch with the words "an" and "aus"; the caller adds `on_click`.
    pub(crate) fn switch(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        on: bool,
    ) -> Stateful<Div> {
        let palette = self.palette;
        div()
            .id(id.into())
            .role(Role::Switch)
            .aria_label(label.into())
            .aria_toggled(toggled(on))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(9.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(if on { palette.ink } else { palette.soft })
            .child(self.t(if on { "switch-on" } else { "switch-off" }))
            .child(
                div()
                    .w(px(36.))
                    .h(px(20.))
                    .p(px(2.))
                    .flex()
                    .rounded(px(10.))
                    .border_1()
                    .map(|track| {
                        if on {
                            track
                                .justify_end()
                                .bg(palette.muted)
                                .border_color(palette.muted)
                        } else {
                            track.border_color(palette.soft)
                        }
                    })
                    .child(div().size(px(14.)).rounded(px(7.)).bg(if on {
                        palette.panel
                    } else {
                        palette.soft
                    })),
            )
    }

    /// Search field; the caller adds `on_click`. Typing goes through the
    /// window's key handler, so the field only shows the text.
    pub(crate) fn search(
        &self,
        id: impl Into<SharedString>,
        placeholder: &str,
        query: &str,
        active: bool,
    ) -> Stateful<Div> {
        let palette = self.palette;
        let highlighted = active || !query.is_empty();
        let text: SharedString = if query.is_empty() {
            placeholder.to_owned().into()
        } else {
            query.to_owned().into()
        };
        div()
            .id(id.into())
            .role(Role::SearchInput)
            .aria_label(placeholder.to_owned())
            .flex_none()
            .w(px(210.))
            .h(px(34.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(7.))
            .bg(palette.raised)
            .border_1()
            .border_color(if highlighted {
                palette.focus
            } else {
                palette.rule
            })
            .cursor_text()
            .text_size(px(13.))
            .child(icon_svg("search", 14., palette.soft))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .text_color(if query.is_empty() {
                        palette.soft
                    } else {
                        palette.ink
                    })
                    .children((active && query.is_empty()).then(|| caret(palette.focus)))
                    .child(div().min_w_0().truncate().child(text))
                    .children((active && !query.is_empty()).then(|| caret(palette.focus))),
            )
            .child(self.key_hint(if highlighted { "Esc" } else { "/" }, false))
    }

    /// Heading of a section, with a note behind it.
    pub(crate) fn heading(
        &self,
        title: impl Into<SharedString>,
        note: impl Into<SharedString>,
    ) -> Div {
        let note = note.into();
        div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_x(px(12.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title.into()),
            )
            .children((!note.is_empty()).then(|| self.note(note)))
    }

    /// Small secondary text.
    pub(crate) fn note(&self, text: impl Into<SharedString>) -> Div {
        div()
            .text_size(px(13.))
            .text_color(self.palette.soft)
            .child(text.into())
    }

    /// Symbol and text in the colour of `status`.
    pub(crate) fn state_line(&self, status: Status, text: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .items_start()
            .gap(px(9.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.palette.status(status))
            .child(div().flex_none().pt(px(4.)).child(self.symbol(status, 12.)))
            .child(div().flex_1().min_w_0().child(text.into()))
    }

    /// Label and value, one row each.
    pub(crate) fn facts(&self, rows: impl IntoIterator<Item = Fact>) -> Div {
        let palette = self.palette;
        div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .text_size(px(13.))
            .children(rows.into_iter().map(move |fact| {
                div()
                    .flex()
                    .gap(px(14.))
                    .child(div().flex_none().text_color(palette.soft).child(fact.label))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_right()
                            .text_color(palette.ink)
                            .when(fact.mono, |value| {
                                value.font_family(MONO).text_size(px(12.))
                            })
                            .child(fact.value),
                    )
            }))
    }

    /// Bar filled to `permille`.
    pub(crate) fn bar(&self, permille: u16, color: Hsla, height: f32) -> Div {
        div()
            .flex_1()
            .min_w(px(60.))
            .h(px(height))
            .rounded(px(2.))
            .overflow_hidden()
            .bg(self.palette.rule)
            .child(
                div()
                    .h_full()
                    .w(relative(f32::from(permille.min(1000)) / 1000.))
                    .bg(color),
            )
    }

    /// Command or tool output.
    pub(crate) fn code(&self, text: impl Into<SharedString>) -> Div {
        div()
            .px(px(12.))
            .py(px(10.))
            .rounded(px(6.))
            .bg(self.palette.panel)
            .text_color(self.palette.ink)
            .font_family(MONO)
            .text_size(px(12.))
            .line_height(relative(1.6))
            .child(text.into())
    }

    /// Raised panel with the details of the selected row.
    pub(crate) fn inspector(
        &self,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        mono: bool,
    ) -> Div {
        div()
            .p(px(18.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .rounded(px(10.))
            .bg(self.palette.raised)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.into()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(self.palette.soft)
                            .when(mono, |subtitle| subtitle.font_family(MONO))
                            .child(subtitle.into()),
                    ),
            )
    }
}

/// A row of [`Kit::facts`].
pub(crate) struct Fact {
    label: SharedString,
    value: SharedString,
    mono: bool,
}

impl Fact {
    pub(crate) fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            mono: false,
        }
    }

    /// The value is a path, branch, version or commit.
    pub(crate) fn mono(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            mono: true,
            ..Self::new(label, value)
        }
    }
}

/// Small panel at the pointer: what is meant, and its value.
pub(crate) struct Tooltip {
    pub(crate) palette: Palette,
    pub(crate) title: SharedString,
    pub(crate) value: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let palette = self.palette;
        // Drawn outside the window's root, so nothing is inherited; the
        // margin keeps it clear of the pointer.
        div().p(px(10.)).child(
            div()
                .debug_selector(|| format!("tooltip {}: {}", self.title, self.value))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(palette.raised)
                .border_1()
                .border_color(palette.rule)
                .shadow_md()
                .font_family(SANS)
                .text_size(px(13.))
                .line_height(relative(1.4))
                .whitespace_nowrap()
                .child(div().text_color(palette.soft).child(self.title.clone()))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.ink)
                        .child(self.value.clone()),
                ),
        )
    }
}

/// Vertical bars, one per value, scaled to `max`.
pub(crate) fn bars(values: &[u64], max: u64, height: f32, color: Hsla, gap: f32) -> Div {
    let max = max.max(1);
    div()
        .w_full()
        .h(px(height))
        .flex()
        .items_end()
        .gap(px(gap))
        .children(values.iter().map(move |value| {
            let share = ratio(*value, max);
            div()
                .flex_1()
                .min_w_0()
                .h(px(if *value == 0 {
                    0.
                } else {
                    (share * height).max(1.5)
                }))
                .bg(color)
        }))
}

/// `value / max` for drawing.
#[expect(
    clippy::cast_precision_loss,
    reason = "only the height of a bar, precise to less than a pixel"
)]
pub(crate) fn ratio(value: u64, max: u64) -> f32 {
    value as f32 / max as f32
}

pub(crate) fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

/// An icon from `assets/icons`, drawn in one colour.
pub(crate) fn icon_svg(name: &str, size: f32, color: Hsla) -> Svg {
    svg()
        .flex_none()
        .size(px(size))
        .path(format!("icons/{name}.svg"))
        .text_color(color)
}

/// Insertion mark behind the typed text.
fn caret(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(1.5))
        .h(px(16.))
        .ml(px(1.))
        .bg(color)
        .into_any_element()
}
