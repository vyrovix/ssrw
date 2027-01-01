//! Containers that arrange a page, and measuring how tall it must be.

use gpui::{
    App, AvailableSpace, Context, Div, Entity, FontWeight, Pixels, Stateful, Window, div,
    prelude::*, px, rgb, size,
};

use super::theme::{BODY_GAP, BORDER, CORNER_RADIUS, FOOTER_HEIGHT};

/// The part of a page that takes up the space above the footer.
pub(crate) fn body() -> Div {
    div().flex_1().min_h_0().flex().flex_col().gap(px(BODY_GAP))
}

/// A body that scrolls when its items do not fit.
pub(crate) fn scroll_body(id: &'static str) -> Stateful<Div> {
    body().id(id).overflow_y_scroll()
}

/// A page whose height depends on which options are chosen. Each option is a
/// number of choices, and a choice only changes the height of its own group.
pub(crate) trait Heights: Render + Sized {
    /// The number of choices of each option.
    fn options(&self) -> Vec<usize>;
    fn choose(&mut self, option: usize, choice: usize, cx: &mut Context<Self>);
}

/// The height the page needs so that nothing in it has to scroll, whatever is
/// chosen. It changes the chosen options, so measure a page that is not shown.
/// This lays out elements, so it can only be called while a window is drawn.
pub(crate) fn tallest<V: Heights>(
    view: &Entity<V>,
    width: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    let height = |window: &mut Window, cx: &mut App| {
        let space = size(
            AvailableSpace::Definite(width),
            AvailableSpace::MaxContent,
        );
        div()
            .w(width)
            .child(view.clone())
            .into_any_element()
            .layout_as_root(space, window, cx)
            .height
    };
    let mut tallest = height(window, cx);
    let options = view.read(cx).options();
    // The groups are stacked, so the tallest choice of each can be kept while
    // the next is tried, without trying every combination.
    for (option, choices) in options.into_iter().enumerate() {
        let mut best = 0;
        let mut best_height = px(0.);
        for choice in 0..choices {
            view.update(cx, |view, cx| view.choose(option, choice, cx));
            let height = height(window, cx);
            if height > best_height {
                (best, best_height) = (choice, height);
            }
        }
        view.update(cx, |view, cx| view.choose(option, best, cx));
        tallest = tallest.max(best_height);
    }
    tallest
}

/// The two buttons at the bottom of a page, such as Back and Continue.
pub(crate) fn navigation(back: Stateful<Div>, forward: Stateful<Div>) -> Div {
    div()
        .flex()
        .gap_2()
        .child(back.flex_1().h(px(FOOTER_HEIGHT)).my_0())
        .child(forward.flex_1().h(px(FOOTER_HEIGHT)).my_0())
}

/// A titled frame around related controls.
pub(crate) fn group(title: &'static str) -> Div {
    area().child(
        div()
            .flex()
            .justify_center()
            .font_weight(FontWeight::BOLD)
            .child(title),
    )
}

/// A box around items that belong together, without a heading.
pub(crate) fn area() -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .gap_2()
        .p_2()
        .border_1()
        .border_color(rgb(BORDER))
        .rounded(px(CORNER_RADIUS))
}

/// Items next to each other, centred vertically.
pub(crate) fn row() -> Div {
    div().flex().items_center().gap_2()
}

/// A label in a fixed column, so that the controls after it line up.
pub(crate) fn labelled(label: &'static str, control: impl IntoElement) -> Div {
    row()
        .child(div().w(px(160.)).flex_shrink_0().child(label))
        .child(div().flex_1().min_w_0().child(control))
}
