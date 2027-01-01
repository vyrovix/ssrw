//! Small controls whose state is kept by the caller, links and alerts.

use gpui::{
    App, ClickEvent, Context, Div, PromptLevel, Stateful, Styled, Window, div, prelude::*, px, rgb,
};

use super::layout::row;
use super::theme::{
    BORDER, BUTTON_HOVER, CONTROL_BACKGROUND, CONTROL_HEIGHT, CONTROL_OVERHANG, FOOTER_HEIGHT,
    LINK_TEXT, TEXT_COLOR,
};
use super::tooltip::Tip;

/// A button at the bottom of a window, which is larger than the others.
pub(crate) fn footer_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    button(id, label).h(px(FOOTER_HEIGHT)).my_0()
}

/// Greys out what cannot be used at the moment.
pub(crate) trait Dim: Styled + Sized {
    fn dimmed(self, dimmed: bool) -> Self {
        if dimmed { self.opacity(0.5) } else { self }
    }
}

impl<T: Styled> Dim for T {}

/// Asks a yes or no question, and acts only on yes.
pub(crate) fn confirm<V: 'static>(
    question: &str,
    window: &mut Window,
    cx: &mut Context<V>,
    action: impl FnOnce(&mut V, &mut Context<V>) + 'static,
) {
    let answer = window.prompt(PromptLevel::Warning, question, None, &["Yes", "No"], cx);
    cx.spawn(async move |this, cx| {
        if let Ok(0) = answer.await {
            this.update(cx, action).ok();
        }
    })
    .detach();
}

pub(crate) fn link(url: &'static str) -> impl IntoElement {
    div()
        .id(url)
        .text_color(rgb(LINK_TEXT))
        .underline()
        .cursor_pointer()
        .child(url)
        .on_click(move |_, _, cx| cx.open_url(url))
}

pub(crate) fn button(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .justify_center()
        .items_center()
        .h(px(CONTROL_HEIGHT + 2. * CONTROL_OVERHANG))
        .my(px(-CONTROL_OVERHANG))
        .px_2()
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(3.))
        .bg(rgb(CONTROL_BACKGROUND))
        .hover(|style| style.bg(rgb(BUTTON_HOVER)))
        .cursor_pointer()
        .child(label)
}

/// A box that can be ticked, followed by its label. The caller keeps the state.
pub(crate) fn checkbox(id: &'static str, label: &'static str, checked: bool) -> Stateful<Div> {
    let tick_box = div()
        .size(px(14.))
        .flex()
        .justify_center()
        .items_center()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CONTROL_BACKGROUND))
        .child(if checked { "✓" } else { "" });
    div()
        .id(id)
        .flex()
        .gap_2()
        .cursor_pointer()
        .items_center()
        .child(tick_box)
        .child(label)
}

/// A checkbox that runs `change` when clicked, unless it is disabled.
pub(crate) fn toggle<V: 'static>(
    id: &'static str,
    label: &'static str,
    checked: bool,
    enabled: bool,
    change: impl Fn(&mut V, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    checkbox(id, label, checked)
        .when(!enabled, |el| el.opacity(0.5).cursor_default())
        .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
            if enabled {
                change(view, cx);
                cx.notify();
            }
        }))
}

/// A message that only has to be acknowledged.
pub(crate) fn alert(level: PromptLevel, message: &str, window: &mut Window, cx: &mut App) {
    // The only answer is OK, so there is nothing to wait for.
    drop(window.prompt(level, message, None, &["OK"], cx));
}

/// A round choice, followed by its label. The caller keeps the state.
pub(crate) fn radio(id: &'static str, label: &'static str, selected: bool) -> Stateful<Div> {
    let dot = div()
        .size(px(14.))
        .flex()
        .justify_center()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(rgb(BORDER))
        .bg(rgb(CONTROL_BACKGROUND))
        .when(selected, |dot| {
            dot.child(div().size(px(6.)).rounded_full().bg(rgb(TEXT_COLOR)))
        });
    row().id(id).cursor_pointer().child(dot).child(label)
}

/// A button for something the GPUI interface cannot do yet.
pub(crate) fn unported_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    button(id, label)
        .opacity(0.5)
        .cursor_default()
        .tip("Not ported to GPUI yet. Use the Qt interface.")
}

/// A bordered area for lines of text, which scrolls when they do not fit.
pub(crate) fn text_box(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .min_w_0()
        .overflow_x_hidden()
        .overflow_y_scroll()
        .px_2()
        .py_1()
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(3.))
        .bg(rgb(CONTROL_BACKGROUND))
}
