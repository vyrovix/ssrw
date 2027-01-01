//! A scroll bar for a scrolling element.

use std::time::{Duration, Instant};

use gpui::{
    Bounds, Context, DispatchPhase, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, ScrollEvent, ScrollHandle, Task, Window, canvas, fill, point, prelude::*,
    px, rgba, size,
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
/// How long after the mouse or scrolling stops the scroll bar is hidden.
const SCROLLBAR_LINGER: Duration = Duration::from_millis(600);
/// How long it takes to fade, grow or shrink.
const SCROLLBAR_TRANSITION: Duration = Duration::from_millis(200);

/// The parts of the scroll bar's appearance that change smoothly.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    width: f32,
    /// The opacity of the thumb, from 0 to 1.
    thumb: f32,
    /// The opacity of the track behind it, from 0 to 1.
    track: f32,
}

const HIDDEN: Look = Look {
    width: SCROLLBAR_THIN,
    thumb: 0.,
    track: 0.,
};
const THIN: Look = Look {
    width: SCROLLBAR_THIN,
    thumb: 0.6,
    track: 0.,
};
const FULL: Look = Look {
    width: SCROLLBAR_WIDTH,
    thumb: 1.,
    track: 1.,
};

/// A transition from one look to another.
struct Fade {
    from: Look,
    to: Look,
    started: Instant,
}

impl Fade {
    fn new(now: Instant) -> Self {
        Fade {
            from: HIDDEN,
            to: HIDDEN,
            started: now,
        }
    }

    /// The look at `now`, and whether the transition is over.
    fn at(&self, now: Instant) -> (Look, bool) {
        let elapsed = now.saturating_duration_since(self.started);
        if elapsed >= SCROLLBAR_TRANSITION {
            return (self.to, true);
        }
        // Fast at first, slowing towards the end.
        let left = 1. - elapsed.as_secs_f32() / SCROLLBAR_TRANSITION.as_secs_f32();
        let amount = 1. - left * left;
        let blend = |from: f32, to: f32| from + (to - from) * amount;
        let look = Look {
            width: blend(self.from.width, self.to.width),
            thumb: blend(self.from.thumb, self.to.thumb),
            track: blend(self.from.track, self.to.track),
        };
        (look, false)
    }

    /// Heads for `to`, starting from how the scroll bar looks now, so that
    /// changing course part of the way does not make it jump.
    fn aim(&mut self, to: Look, now: Instant) {
        if to != self.to {
            self.from = self.at(now).0;
            self.to = to;
            self.started = now;
        }
    }
}

/// A color with the given opacity, from 0 to 1.
fn faded(color: u32, opacity: f32) -> u32 {
    // The last byte is the opacity.
    (color << 8) | (opacity * 255.).round() as u32
}

/// A scroll bar drawn over the right edge of the element tracking its handle.
/// It is hidden while nothing happens, thin while the mouse moves or the
/// element scrolls, and full size while the mouse is on it. The thumb can be dragged, and a click beside it
/// brings it there.
pub(crate) struct Scrollbar {
    handle: ScrollHandle,
    /// How far down the thumb it is held, while it is being dragged.
    grab: Option<f32>,
    /// Whether the mouse was last seen over the scroll bar.
    hovered: bool,
    /// Set while the mouse is moving or scrolling, and cleared by this task.
    hide: Option<Task<()>>,
    fade: Fade,
}

impl Scrollbar {
    pub(crate) fn new(handle: ScrollHandle) -> Self {
        Scrollbar {
            handle,
            grab: None,
            hovered: false,
            hide: None,
            fade: Fade::new(Instant::now()),
        }
    }

    /// Shows the thin thumb until the mouse and scrolling have stopped for a
    /// while.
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

    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let hidden = f32::from(self.handle.max_offset().y);
        if hidden <= 0. {
            // So that it fades in when there is something to scroll again.
            self.fade = Fade::new(Instant::now());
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
        let now = Instant::now();
        let target = if self.hovered || self.grab.is_some() {
            FULL
        } else if self.hide.is_some() {
            THIN
        } else {
            HIDDEN
        };
        self.fade.aim(target, now);
        let (look, done) = self.fade.at(now);
        if !done {
            window.request_animation_frame();
        }
        let round = px(SCROLLBAR_WIDTH / 2.);
        if look.track > 0. {
            let track = rgba(faded(BUTTON_HOVER, look.track));
            window.paint_quad(fill(bounds, track).corner_radii(round));
        }
        if look.thumb > 0. {
            let color = if self.grab.is_some() {
                TITLE_TEXT
            } else {
                BORDER
            };
            let thumb = part(top, look.width, height);
            window.paint_quad(fill(thumb, rgba(faded(color, look.thumb))).corner_radii(round));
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
        window.on_mouse_event({
            let this = this.clone();
            let handle = self.handle.clone();
            move |event: &ScrollEvent, phase, _, cx| {
                // Seen on the way in, before the scrolled element uses it up.
                if phase != DispatchPhase::Capture || !handle.bounds().contains(&event.position) {
                    return;
                }
                this.update(cx, |this, cx| this.moved(cx)).ok();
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

    #[test]
    fn fade_changes_course_without_jumping() {
        let start = Instant::now();
        let mut fade = Fade::new(start);
        fade.aim(FULL, start);
        let halfway = start + SCROLLBAR_TRANSITION / 2;
        let (before, done) = fade.at(halfway);
        assert!(!done);
        assert!(before.width > HIDDEN.width && before.width < FULL.width);
        fade.aim(THIN, halfway);
        assert_eq!(fade.at(halfway).0, before);
        assert_eq!(fade.at(halfway + SCROLLBAR_TRANSITION), (THIN, true));
    }
}
