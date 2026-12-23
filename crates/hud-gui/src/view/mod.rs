//! Drawing the main window from the [`Model`].

pub(crate) mod ai;
pub(crate) mod dialogs;
pub(crate) mod log;
pub(crate) mod overview;
pub(crate) mod settings;
pub(crate) mod setup;
pub(crate) mod shell;
pub(crate) mod updates;
pub(crate) mod widgets;
pub(crate) mod workspaces;

use std::cell::Cell;
use std::ops::{Deref, Range};
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, Pixels, ScrollHandle, SharedString, UniformList,
    UniformListScrollHandle, Window, canvas, div, px, uniform_list,
};

use crate::model::Model;
use crate::update::Msg;
use widgets::{DISPLAY, Kit};

/// Hands a message to the window's state.
pub(crate) type Dispatch = Rc<dyn Fn(Msg, &mut Window, &mut App)>;
/// Draws some rows of a list from the state as it is then.
pub(crate) type RowsOf = fn(&Ui<'_>, Range<usize>) -> Vec<AnyElement>;
/// Runs a [`RowsOf`] while a list is laid out.
pub(crate) type DrawRows = Rc<dyn Fn(RowsOf, Range<usize>, &mut App) -> Vec<AnyElement>>;

/// Scroll positions and what else belongs to the window, not to the model.
#[derive(Clone, Default)]
pub(crate) struct Scrolls {
    /// Content of the open section.
    pub(crate) content: ScrollHandle,
    pub(crate) repos: UniformListScrollHandle,
    pub(crate) log: UniformListScrollHandle,
    /// Where the selected row was drawn last.
    pub(crate) selected: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// Everything a view needs to draw itself.
pub(crate) struct Ui<'a> {
    pub(crate) kit: Kit,
    pub(crate) model: &'a Model,
    pub(crate) dispatch: Dispatch,
    pub(crate) draw_rows: DrawRows,
    pub(crate) scrolls: &'a Scrolls,
    /// Width of the area next to the sidebar.
    pub(crate) width: f32,
    /// Too narrow for the full sidebar and details next to a list.
    pub(crate) narrow: bool,
}

impl Deref for Ui<'_> {
    type Target = Kit;

    fn deref(&self) -> &Kit {
        &self.kit
    }
}

impl Ui<'_> {
    /// Click handler that sends `msg`.
    pub(crate) fn send(&self, msg: Msg) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let dispatch = Rc::clone(&self.dispatch);
        move |_, window, cx| dispatch(msg.clone(), window, cx)
    }

    /// Title line: name, note and controls on the right.
    pub(crate) fn header(
        &self,
        title: &str,
        note: impl Into<SharedString>,
        tools: impl IntoIterator<Item = AnyElement>,
    ) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.))
            .gap_y(px(10.))
            .child(
                div()
                    .flex_auto()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(px(14.))
                    .child(
                        div()
                            .font_family(DISPLAY)
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_size(px(26.))
                            .line_height(px(34.))
                            .child(self.t(title)),
                    )
                    .child(self.note(note)),
            )
            .children(tools)
    }

    /// Scrolling content of a section.
    pub(crate) fn scroll(&self, id: &'static str) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scrolls.content)
            .flex()
            .flex_col()
    }

    /// Remembers where the selected row is, so it can be scrolled into view.
    pub(crate) fn mark_selected(&self) -> impl IntoElement + use<> {
        let selected = Rc::clone(&self.scrolls.selected);
        canvas(
            move |bounds, _, _| selected.set(Some(bounds)),
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    /// List that only draws the rows in view; all rows have the same height.
    pub(crate) fn list(
        &self,
        id: &'static str,
        count: usize,
        handle: &UniformListScrollHandle,
        rows: RowsOf,
    ) -> UniformList {
        let draw = Rc::clone(&self.draw_rows);
        uniform_list(id, count, move |range, _, cx| draw(rows, range, cx)).track_scroll(handle)
    }
}
