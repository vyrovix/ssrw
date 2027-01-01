//! Text shown while the pointer rests on an element.

use std::time::Duration;

use gpui::{
    AnyWindowHandle, App, Bounds, Context, Div, Global, MouseButton, Stateful, Window, div, point,
    prelude::*, px, rgb, size,
};

use super::popup::{open_popup, text_width};
use super::theme::{TEXT_COLOR, TOOLTIP_BACKGROUND, TOOLTIP_BORDER, TOOLTIP_SIZE};

const TOOLTIP_DELAY: Duration = Duration::from_millis(500);
const TOOLTIP_LINE: f32 = 19.;

#[derive(Default)]
struct Tooltips {
    /// Changes whenever a tooltip that is waiting to appear no longer should.
    generation: u64,
    open: Option<AnyWindowHandle>,
}

impl Global for Tooltips {}

struct Tooltip(&'static str);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .px_1()
            .py(px(2.))
            .border_1()
            .border_color(rgb(TOOLTIP_BORDER))
            .bg(rgb(TOOLTIP_BACKGROUND))
            .text_color(rgb(TEXT_COLOR))
            .text_size(px(TOOLTIP_SIZE))
            .line_height(px(TOOLTIP_LINE))
            .child(self.0)
    }
}

/// Removes the tooltip that is shown or about to be.
pub(crate) fn hide_tooltip(cx: &mut App) {
    let tooltips = cx.default_global::<Tooltips>();
    tooltips.generation += 1;
    if let Some(open) = tooltips.open.take() {
        open.update(cx, |_, window, _| window.remove_window()).ok();
    }
}

fn show_tooltip(text: &'static str, window: &mut Window, cx: &mut App) {
    // Text wraps only if it is wider than the screen.
    let limit = window
        .display(cx)
        .map_or(f32::MAX, |display| f32::from(display.bounds().size.width));
    let widths: Vec<f32> = text.lines().map(|line| text_width(line, window)).collect();
    // The padding, the border and a little to spare.
    let width = (widths.iter().copied().fold(0., f32::max) + 14.).min(limit);
    let lines: f32 = widths
        .iter()
        .map(|line| {
            if *line + 14. <= width {
                1.
            } else {
                // One more, as lines break between words.
                (line / (width - 14.)).ceil() + 1.
            }
        })
        .sum();
    let height = lines * TOOLTIP_LINE + 6.;

    // Below and to the right of the pointer. The anchor must be in the window.
    let mouse = window.mouse_position();
    let viewport = window.viewport_size();
    let x = (f32::from(mouse.x) + 14.).min(f32::from(viewport.width) - 1.);
    let y = f32::from(mouse.y).max(0.);
    let tall = (f32::from(viewport.height) - y).min(22.).max(1.);
    let anchor = Bounds::new(point(px(x), px(y)), size(px(1.), px(tall)));

    let view = cx.new(|_| Tooltip(text));
    let opening = open_popup(view, anchor, size(px(width), px(height)), window, cx);
    let generation = cx.default_global::<Tooltips>().generation;
    cx.spawn(async move |cx| {
        let Some((handle, _)) = opening.await else {
            return;
        };
        cx.update(|cx| {
            let tooltips = cx.default_global::<Tooltips>();
            if tooltips.generation == generation {
                tooltips.open = Some(handle.into());
            } else {
                // Hidden while the window was still opening.
                handle
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            }
        });
    })
    .detach();
}

/// Adds a tooltip to an element.
pub(crate) trait Tip {
    fn tip(self, text: &'static str) -> Self;
}

impl Tip for Stateful<Div> {
    fn tip(self, text: &'static str) -> Self {
        self.on_hover(move |hovered, window, cx| {
            hide_tooltip(cx);
            if !*hovered {
                return;
            }
            let generation = cx.default_global::<Tooltips>().generation;
            window
                .spawn(cx, async move |cx| {
                    cx.background_executor().timer(TOOLTIP_DELAY).await;
                    cx.update(|window, cx| {
                        if cx.default_global::<Tooltips>().generation == generation {
                            show_tooltip(text, window, cx);
                        }
                    })
                    .ok();
                })
                .detach();
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| hide_tooltip(cx))
    }
}
