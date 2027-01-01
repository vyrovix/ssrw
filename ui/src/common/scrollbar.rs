//! A scroll bar for a scrolling element.

use std::time::Duration;

use gpui::{
    Bounds, Context, DispatchPhase, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollHandle, Task, Window, canvas, fill, point, prelude::*, px, rgb,
    rgba, size,
};

use super::theme::{BORDER, BUTTON_HOVER, TITLE_TEXT};

const SCROLLBAR_WIDTH: f32 = 10.;
/// The shortest thumb that is still easy to grab.
const THUMB_MIN: f32 = 24.;

/// The top and height of a scroll bar's thumb, for a view of height `view`
/// with `hidden` more out of sight, of which `scrolled` is above it.
fn thumb(view: f32, hidden: f32, scrolled: f32) -> (f32, f32) {
    let height = (view * view / (view + hidden)).max(THUMB_MIN).min(view);
    let top = (view - height) * (scrolled / hidden).clamp(0., 1.);
    (top, height)
}

/// The width of the thumb shown while the mouse is moving elsewhere.
const SCROLLBAR_THIN: f32 = 5.;
/// How long after the mouse stops the scroll bar is hidden.
const SCROLLBAR_LINGER: Duration = Duration::from_millis(800);

/// A scroll bar drawn over the right edge of the element tracking its handle.
/// It is hidden while the mouse is still, thin while it moves, and full size
/// while the mouse is on it. The thumb can be dragged, and a click beside it
/// brings it there.
pub(crate) struct Scrollbar {
    handle: ScrollHandle,
    /// How far down the thumb it is held, while it is being dragged.
    grab: Option<f32>,
    /// Whether the mouse was last seen over the scroll bar.
    hovered: bool,
    /// Set while the mouse is moving, and cleared by this task.
    hide: Option<Task<()>>,
}

impl Scrollbar {
    pub(crate) fn new(handle: ScrollHandle) -> Self {
        Scrollbar {
            handle,
            grab: None,
            hovered: false,
            hide: None,
        }
    }

    /// Shows the thin thumb until the mouse has been still for a while.
    fn moved(&mut self, cx: &mut Context<Self>) {
        if self.hide.is_none() {
            cx.notify();
        }
        // Replacing the task restarts the wait.
        self.hide = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SCROLLBAR_LINGER).await;
            this.update(cx, |this, cx| {
                this.hide = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// Scrolls so that the point of the thumb that is held is at `y`, measured
    /// from the top of the scroll bar.
    fn drag(&self, y: f32, view: f32) {
        let Some(held) = self.grab else {
            return;
        };
        let hidden = f32::from(self.handle.max_offset().y);
        let (_, height) = thumb(view, hidden, 0.);
        let free = (view - height).max(1.);
        let mut offset = self.handle.offset();
        offset.y = px(-hidden * ((y - held) / free).clamp(0., 1.));
        self.handle.set_offset(offset);
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let hidden = f32::from(self.handle.max_offset().y);
        if hidden <= 0. {
            return;
        }
        let view = f32::from(bounds.size.height);
        let origin = f32::from(bounds.origin.y);
        let (top, height) = thumb(view, hidden, -f32::from(self.handle.offset().y));
        let part = |top: f32, width: f32, height: f32| {
            Bounds::new(
                point(bounds.right() - px(width), bounds.origin.y + px(top)),
                size(px(width), px(height)),
            )
        };
        let round = px(SCROLLBAR_WIDTH / 2.);
        if self.hovered || self.grab.is_some() {
            let color = if self.grab.is_some() {
                TITLE_TEXT
            } else {
                BORDER
            };
            window.paint_quad(fill(bounds, rgb(BUTTON_HOVER)).corner_radii(round));
            let full = part(top, SCROLLBAR_WIDTH, height);
            window.paint_quad(fill(full, rgb(color)).corner_radii(round));
        } else if self.hide.is_some() {
            // The last byte is the opacity.
            let thin = part(top, SCROLLBAR_THIN, height);
            window.paint_quad(fill(thin, rgba((BORDER << 8) | 0x99)).corner_radii(round));
        }

        let this = cx.weak_entity();
        window.on_mouse_event({
            let this = this.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                // Before what is underneath sees it.
                if phase != DispatchPhase::Capture
                    || event.button != MouseButton::Left
                    || !bounds.contains(&event.position)
                {
                    return;
                }
                let y = f32::from(event.position.y) - origin;
                this.update(cx, |this, cx| {
                    // Beside the thumb, its middle comes to the pointer.
                    let beside = y < top || y >= top + height;
                    this.grab = Some(if beside { height / 2. } else { y - top });
                    this.drag(y, view);
                    cx.notify();
                })
                .ok();
                cx.stop_propagation();
                window.refresh();
            }
        });
        window.on_mouse_event({
            let this = this.clone();
            move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                this.update(cx, |this, cx| {
                    let hovered = bounds.contains(&event.position);
                    if this.hovered != hovered {
                        this.hovered = hovered;
                        cx.notify();
                    }
                    // The release may have happened outside the window.
                    if event.pressed_button != Some(MouseButton::Left) {
                        this.grab = None;
                    }
                    if this.grab.is_some() {
                        this.drag(f32::from(event.position.y) - origin, view);
                        window.refresh();
                    }
                    this.moved(cx);
                })
                .ok();
            }
        });
        window.on_mouse_event({
            let this = this.clone();
            move |_: &MouseUpEvent, _, _, cx| {
                this.update(cx, |this, cx| {
                    if this.grab.take().is_some() {
                        cx.notify();
                    }
                })
                .ok();
            }
        });
        window.on_mouse_event(move |_: &MouseExitEvent, _, _, cx| {
            this.update(cx, |this, cx| {
                this.hovered = false;
                cx.notify();
            })
            .ok();
        });
    }
}

impl Render for Scrollbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        canvas(
            |_, _, _| (),
            // Painted after the scrolled element is laid out, so it is up to date.
            move |bounds, _, window, cx| {
                this.update(cx, |this, cx| this.paint(bounds, window, cx));
            },
        )
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(px(SCROLLBAR_WIDTH))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_thumb_reaches_both_ends() {
        assert_eq!(thumb(100., 300., 0.), (0., 25.));
        assert_eq!(thumb(100., 300., 300.), (75., 25.));
        // Never too small to grab.
        assert_eq!(thumb(100., 9900., 9900.), (76., THUMB_MIN));
    }
}
