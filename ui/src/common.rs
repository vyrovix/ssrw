//! Constants, widgets and settings handling shared by the windows.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use std::{fs, io};

use gpui::popup::{PopupAnchor, PopupConstraintAdjustment, PopupGravity, PopupOptions};
use gpui::{
    AnyWindowHandle, App, AvailableSpace, Bounds, ClickEvent, Context, CursorStyle, Decorations, DispatchPhase, Div, Entity,
    EventEmitter, FocusHandle, FontWeight, Global, KeyDownEvent, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels,
    PromptLevel, ResizeEdge, ScrollEvent, ScrollHandle, SharedString, Size, Stateful, Task, TitlebarOptions,
    WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle,
    WindowKind, WindowOptions, canvas, div, fill, point, prelude::*, px, relative, rgb, rgba, size,
};

// Replace PROJECT_URL with SSRWs website if it ever gets one besides its GitHub.
pub(crate) const PROJECT_URL: &str = "https://github.com/vyrovix/ssrw";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/vyrovix/ssrw";
//pub(crate) const UPSTREAM_SOURCE_URL: &str = "https://github.com/MaartenBaert/ssr";
pub(crate) const CORNER_RADIUS: f32 = 5.;
// Every font size in the interface. Line heights follow them.
const TOOLTIP_SIZE: f32 = 15.;
const TEXT_SIZE: f32 = 15.;
const LINE_HEIGHT: f32 = 1.2;
/// Controls are as tall as a line of text, so that a line with a control takes
/// no more room than one without.
pub(crate) const CONTROL_HEIGHT: f32 = TEXT_SIZE * LINE_HEIGHT;
/// How far a button, dropdown or text field reaches above and below its line,
/// into the gap between lines. Change this to resize them without moving
/// anything else. The gap is 8, so from 4 the controls of two lines touch.
const CONTROL_OVERHANG: f32 = 3.;
/// The buttons at the bottom of a page are larger.
pub(crate) const FOOTER_HEIGHT: f32 = 27.;
pub(crate) const TITLE_SIZE: f32 = 24.;
/// Left and right of both the title bar and the contents.
pub(crate) const WINDOW_PADDING_X: f32 = 12.;
/// Above the title bar.
const TITLE_PADDING_TOP: f32 = 12.;
/// Between the title bar, ours or the system's, and the contents.
const BETWEEN_TITLE_AND_CONTENT: f32 = 12.;
/// Below the contents.
const CONTENT_PADDING_BOTTOM: f32 = 12.;
/// Between the items in a page's body.
const BODY_GAP: f32 = 12.;

// Every color in the interface.
const BACKGROUND: u32 = 0xf9f8f6;
const TEXT_COLOR: u32 = 0x000000;
const TITLE_TEXT: u32 = 0x77767b;
const LINK_TEXT: u32 = 0x0000ee;
const BORDER: u32 = 0xb8b6b3;
const CONTROL_BACKGROUND: u32 = 0xfefefd;
const BUTTON_HOVER: u32 = 0xf0efed;
const TITLE_BUTTON_HOVER: u32 = 0xe6e5e3;
const TITLE_BUTTON_SYMBOL: u32 = 0x5e5c64;
const TOOLTIP_BACKGROUND: u32 = 0xffffdc;
const TOOLTIP_BORDER: u32 = 0x77767b;

pub(crate) fn link(url: &'static str) -> impl IntoElement {
    div()
        .id(url)
        .text_color(rgb(LINK_TEXT))
        .underline()
        .cursor_pointer()
        .child(url)
        .on_click(move |_, _, cx| cx.open_url(url))
}

pub(crate) fn window_options(
    title: SharedString,
    initial: Size<Pixels>,
    minimum: Size<Pixels>,
    cx: &App,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, initial, cx))),
        window_min_size: Some(minimum),
        titlebar: Some(TitlebarOptions {
            title: Some(title),
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Server),
        // Lets the area outside the rounded corners show what is behind.
        window_background: WindowBackgroundAppearance::Transparent,
        is_resizable: true,
        ..Default::default()
    }
}

/// A whole window: the title bar, the body and the footer below it.
pub(crate) fn page(
    window: &Window,
    title: SharedString,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> Div {
    let (root, edges) = frame(window, title);
    let footer = div().flex().flex_col().flex_shrink_0().child(footer);
    root.child(content().child(body).child(footer))
        // Last, so that the edges lie above the contents.
        .children(edges)
}

/// The background of a window and, where the compositor leaves decorations to
/// us, its title bar. The second value holds the resize edges, which must be
/// added after the contents so that they lie above them.
fn frame(window: &Window, title: SharedString) -> (Div, Vec<Div>) {
    let (own_frame, radius) = match window.window_decorations() {
        Decorations::Client { tiling } => {
            (true, if tiling.is_tiled() { 0. } else { CORNER_RADIUS })
        }
        _ => (false, 0.),
    };
    let root = div()
        .relative()
        .size_full()
        .rounded(px(radius))
        .flex()
        .flex_col()
        .bg(rgb(BACKGROUND))
        .text_color(rgb(TEXT_COLOR))
        .text_size(px(TEXT_SIZE))
        .line_height(relative(LINE_HEIGHT));
    if !own_frame {
        return (root, Vec::new());
    }
    let controls = [Control::Minimize, Control::Maximize, Control::Close];
    let title_bar = div()
        .flex()
        .items_center()
        .px(px(WINDOW_PADDING_X))
        .pt(px(TITLE_PADDING_TOP))
        // As wide as the buttons, so that the title is centred in the window.
        .child(div().w(px(22. * controls.len() as f32)))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_color(rgb(TITLE_TEXT))
                .child(title)
                .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
        )
        .children(controls.map(control));
    let edges = [
        ResizeEdge::Top,
        ResizeEdge::Bottom,
        ResizeEdge::Left,
        ResizeEdge::Right,
        ResizeEdge::TopLeft,
        ResizeEdge::TopRight,
        ResizeEdge::BottomLeft,
        ResizeEdge::BottomRight,
    ];
    (
        root.child(title_bar),
        edges.into_iter().map(resize_handle).collect(),
    )
}

/// The container for everything in a window below the title bar.
fn content() -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap_2()
        .px(px(WINDOW_PADDING_X))
        .pt(px(BETWEEN_TITLE_AND_CONTENT))
        .pb(px(CONTENT_PADDING_BOTTOM))
}

/// The part of a page that takes up the space above the footer.
pub(crate) fn body() -> Div {
    div().flex_1().min_h_0().flex().flex_col().gap(px(BODY_GAP))
}

/// A body that scrolls when its items do not fit.
pub(crate) fn scroll_body(id: &'static str) -> Stateful<Div> {
    body().id(id).overflow_y_scroll()
}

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

#[derive(Clone, Copy)]
enum Control {
    Minimize,
    Maximize,
    Close,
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

/// A title bar button whose symbol is drawn, so that all three match.
fn control(kind: Control) -> gpui::Stateful<gpui::Div> {
    let symbol = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
            let lines: &[&[(f32, f32)]] = match kind {
                Control::Minimize => &[&[(0., 9.), (10., 9.)]],
                Control::Maximize => &[&[(0., 0.), (10., 0.), (10., 10.), (0., 10.), (0., 0.)]],
                Control::Close => &[&[(0., 0.), (10., 10.)], &[(10., 0.), (0., 10.)]],
            };
            for line in lines {
                let mut path = PathBuilder::stroke(px(1.5));
                path.move_to(at(line[0].0, line[0].1));
                for &(x, y) in &line[1..] {
                    path.line_to(at(x, y));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(TITLE_BUTTON_SYMBOL));
                }
            }
        },
    )
    .size(px(10.));

    let id = match kind {
        Control::Minimize => "minimize",
        Control::Maximize => "maximize",
        Control::Close => "close-window",
    };
    div()
        .id(id)
        .size(px(22.))
        .flex()
        .justify_center()
        .items_center()
        .rounded(px(3.))
        .hover(|style| style.bg(rgb(TITLE_BUTTON_HOVER)))
        .cursor_pointer()
        .child(symbol)
        .on_click(move |_, window, _| match kind {
            Control::Minimize => window.minimize_window(),
            Control::Maximize => window.zoom_window(),
            Control::Close => window.remove_window(),
        })
}

/// An invisible strip along an edge or corner that resizes the window.
fn resize_handle(edge: ResizeEdge) -> gpui::Div {
    let side = px(5.);
    let corner = px(10.);
    let zero = px(0.);
    let handle = div().absolute();
    let handle = match edge {
        ResizeEdge::Top => handle.top(zero).left(corner).right(corner).h(side),
        ResizeEdge::Bottom => handle.bottom(zero).left(corner).right(corner).h(side),
        ResizeEdge::Left => handle.left(zero).top(corner).bottom(corner).w(side),
        ResizeEdge::Right => handle.right(zero).top(corner).bottom(corner).w(side),
        ResizeEdge::TopLeft => handle.top(zero).left(zero).size(corner),
        ResizeEdge::TopRight => handle.top(zero).right(zero).size(corner),
        ResizeEdge::BottomLeft => handle.bottom(zero).left(zero).size(corner),
        ResizeEdge::BottomRight => handle.bottom(zero).right(zero).size(corner),
    };
    let cursor = match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    };
    handle
        .cursor(cursor)
        .on_mouse_down(MouseButton::Left, move |_, window, _| {
            window.start_window_resize(edge)
        })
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

/// Opens a window below `anchor`, which is in the coordinates of `window`. It
/// may reach past the edges of that window, but stays on the screen. The second
/// value is set where we had to place it ourselves (X11).
///
/// The window opens after the current update, so the caller has to await the
/// result, and close the window if it is no longer wanted by then.
fn open_popup<V: Render>(
    view: Entity<V>,
    anchor: Bounds<Pixels>,
    wanted: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Task<Option<(WindowHandle<V>, bool)>> {
    let display = window.display(cx);
    let display_id = display.as_ref().map(|display| display.id());
    let options = move |kind, bounds| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        kind,
        is_movable: false,
        is_resizable: false,
        display_id,
        ..Default::default()
    };

    // Wayland: the compositor places the popup against its parent.
    let popup = PopupOptions {
        parent: window.window_handle(),
        anchor_rect: anchor,
        anchor: PopupAnchor::BottomLeft,
        gravity: PopupGravity::BottomRight,
        constraint_adjustment: PopupConstraintAdjustment::SLIDE_X
            | PopupConstraintAdjustment::FLIP_Y
            | PopupConstraintAdjustment::RESIZE_Y,
        offset: Default::default(),
        grab: false,
    };
    let native = view.clone();
    let bounds = Bounds::new(anchor.origin, wanted);
    let screen = display.map(|display| display.bounds());
    let parent = window.bounds().origin;

    cx.spawn(async move |cx| {
        if let Ok(handle) = cx
            .open_window(
                options(WindowKind::AnchoredPopup(popup), bounds),
                move |_, _| native,
            )
            .await
        {
            return Some((handle, false));
        }

        // Elsewhere we give the position on the screen.
        let screen = screen?;
        let [screen_x, screen_y, screen_width, screen_height] = [
            screen.origin.x,
            screen.origin.y,
            screen.size.width,
            screen.size.height,
        ]
        .map(f32::from);
        let x = f32::from(parent.x) + f32::from(anchor.origin.x);
        let top = f32::from(parent.y) + f32::from(anchor.origin.y);
        let bottom = top + f32::from(anchor.size.height);
        let below = screen_y + screen_height - bottom;
        let above = top - screen_y;
        let width = f32::from(wanted.width).min(screen_width);
        let height = f32::from(wanted.height);
        let (y, height) = if height <= below || below >= above {
            (bottom, height.min(below))
        } else {
            (top - height.min(above), height.min(above))
        };
        let x = x.min(screen_x + screen_width - width).max(screen_x);
        let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height.max(1.))));
        cx.open_window(options(WindowKind::PopUp, bounds), move |_, _| view)
            .await
            .ok()
            .map(|handle| (handle, true))
    })
}

/// The width of one line of text in the interface's font.
fn text_width(text: &str, window: &Window) -> f32 {
    let run = window.text_style().to_run(text.len());
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(TEXT_SIZE),
        &[run],
        None,
    );
    f32::from(line.x_for_index(text.len()))
}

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

/// Sent when the user picks an item of a [`Dropdown`].
pub(crate) struct Picked;

const ITEM_HEIGHT: f32 = 24.;
const LIST_HEIGHT: f32 = 240.;

/// The window below an open [`Dropdown`].
struct DropdownList {
    items: Vec<SharedString>,
    owner: WeakEntity<Dropdown>,
}

impl Render for DropdownList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = self.items.iter().enumerate().map(|(index, item)| {
            div()
                .id(("item", index))
                .flex()
                .items_center()
                .flex_shrink_0()
                .h(px(ITEM_HEIGHT))
                .px_2()
                .whitespace_nowrap()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(BUTTON_HOVER)))
                .child(item.clone())
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.owner
                        .update(cx, |owner, cx| owner.pick(index, cx))
                        .ok();
                    window.remove_window();
                }))
        });
        div()
            .id("list")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(CONTROL_BACKGROUND))
            .text_color(rgb(TEXT_COLOR))
            .text_size(px(TEXT_SIZE))
            .line_height(relative(LINE_HEIGHT))
            .children(items)
    }
}

/// Where the button and its window were when the list was opened.
type Placement = (Bounds<Pixels>, Bounds<Pixels>);

struct OpenList {
    window: WindowHandle<DropdownList>,
    placement: Placement,
    /// Placed by us, so it never has the keyboard.
    positioned: bool,
}

/// A combo box.
pub(crate) struct Dropdown {
    id: &'static str,
    items: Vec<SharedString>,
    selected: usize,
    open: Option<OpenList>,
    /// The number of the list that is still opening, if one is.
    opening: Option<u64>,
    /// How many lists have been asked for.
    requests: u64,
    /// Where the button was last drawn.
    button: Rc<Cell<Bounds<Pixels>>>,
    enabled: bool,
    tip: Option<&'static str>,
}

impl EventEmitter<Picked> for Dropdown {}

impl Dropdown {
    pub(crate) fn new(id: &'static str, items: Vec<String>, tip: Option<&'static str>) -> Self {
        Dropdown {
            id,
            items: items.into_iter().map(Into::into).collect(),
            selected: 0,
            open: None,
            opening: None,
            requests: 0,
            button: Rc::default(),
            enabled: true,
            tip,
        }
    }

    pub(crate) fn selected(&self) -> usize {
        self.selected
    }

    pub(crate) fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index.min(self.items.len().saturating_sub(1));
        cx.notify();
    }

    pub(crate) fn set_items(&mut self, items: Vec<String>, cx: &mut Context<Self>) {
        self.items = items.into_iter().map(Into::into).collect();
        self.select(self.selected, cx);
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.enabled = enabled;
        if !enabled {
            self.close(cx);
        }
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.opening = None;
        if let Some(open) = self.open.take() {
            open.window
                .update(cx, |_, window, _| window.remove_window())
                .ok();
            cx.notify();
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        // The list closes itself.
        self.open = None;
        self.opening = None;
        self.selected = index;
        cx.emit(Picked);
        cx.notify();
    }

    /// Opens the list below the button, or closes it.
    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() || self.opening.is_some() {
            self.close(cx);
            return;
        }
        if !self.enabled || self.items.is_empty() {
            return;
        }
        let anchor = self.button.get();
        let width = self
            .items
            .iter()
            .map(|item| text_width(item, window) + 24.)
            .fold(f32::from(anchor.size.width), f32::max);
        let height = (self.items.len() as f32 * ITEM_HEIGHT + 2.).min(LIST_HEIGHT);
        let list = DropdownList {
            items: self.items.clone(),
            owner: cx.weak_entity(),
        };
        let view = cx.new(|_| list);
        let wanted = size(px(width), px(height));
        let opening = open_popup(view, anchor, wanted, window, cx);
        let placement = (anchor, window.bounds());
        self.requests += 1;
        let request = self.requests;
        self.opening = Some(request);
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            let unwanted = this.update(cx, |this, cx| {
                if this.opening != Some(request) {
                    return opened.map(|(handle, _)| handle);
                }
                this.opening = None;
                this.open = opened.map(|(handle, positioned)| OpenList {
                    window: handle,
                    placement,
                    positioned,
                });
                cx.notify();
                None
            });
            // Closed while the window was still opening.
            if let Ok(Some(handle)) = unwanted {
                handle
                    .update(cx, |_, window, _| window.remove_window())
                    .ok();
            }
        })
        .detach();
        cx.notify();
    }
}

impl Render for Dropdown {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.items.get(self.selected).cloned().unwrap_or_default();
        let enabled = self.enabled;
        let button = self.button.clone();
        let open = self
            .open
            .as_ref()
            .map(|open| (open.placement, open.positioned));
        let owner = cx.weak_entity();
        // Records where the button is, and closes the list if it moves away.
        let tracker = canvas(
            move |bounds, window, cx| {
                button.set(bounds);
                let Some((placement, positioned)) = open else {
                    return;
                };
                let moved = placement != (bounds, window.bounds());
                if moved || (positioned && !window.is_window_active()) {
                    window.defer(cx, move |_, cx| {
                        owner.update(cx, |this, cx| this.close(cx)).ok();
                    });
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .id(self.id)
            .relative()
            .flex()
            .items_center()
            .gap_2()
            .h(px(CONTROL_HEIGHT + 2. * CONTROL_OVERHANG))
            .my(px(-CONTROL_OVERHANG))
            .px_2()
            .border_1()
            .border_color(rgb(BORDER))
            .rounded(px(3.))
            .bg(rgb(CONTROL_BACKGROUND))
            .child(div().flex_1().min_w_0().truncate().child(current))
            .child("▾")
            .child(tracker)
            .when(!enabled, |el| el.opacity(0.5))
            .when_some(self.tip, |el, tip| el.tip(tip))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle(window, cx)))
            // A click anywhere else in this window closes the list.
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close(cx)))
    }
}

/// How long a step button is held before it repeats, and how often it then does.
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);

/// A line of text, or with a range, a number.
pub(crate) struct TextField {
    id: &'static str,
    text: String,
    /// In characters.
    cursor: usize,
    range: Option<(u32, u32)>,
    enabled: bool,
    tip: Option<&'static str>,
    focus: FocusHandle,
    /// Whether a number field has buttons to step it.
    arrows: bool,
    /// Steps the number for as long as one of those buttons is held.
    repeat: Option<Task<()>>,
}

impl TextField {
    pub(crate) fn new(
        id: &'static str,
        range: Option<(u32, u32)>,
        tip: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> Self {
        TextField {
            id,
            text: String::new(),
            cursor: 0,
            range,
            enabled: true,
            tip,
            focus: cx.focus_handle(),
            arrows: false,
            repeat: None,
        }
    }

    /// Adds buttons that step a number. The arrow keys and scroll wheel step
    /// it with or without them.
    pub(crate) fn show_arrows(&mut self) {
        self.arrows = true;
    }

    /// Steps once, then again and again until `stop_stepping`.
    fn start_stepping(&mut self, by: i64, cx: &mut Context<Self>) {
        self.step(by, cx);
        self.repeat = Some(cx.spawn(async move |this, cx| {
            let mut wait = REPEAT_DELAY;
            loop {
                cx.background_executor().timer(wait).await;
                if this.update(cx, |this, cx| this.step(by, cx)).is_err() {
                    break;
                }
                wait = REPEAT_INTERVAL;
            }
        }));
    }

    fn stop_stepping(&mut self) {
        // Dropping the task cancels it.
        self.repeat = None;
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The value, brought into range.
    pub(crate) fn number(&self) -> u32 {
        let value = self.text.parse().unwrap_or(0);
        match self.range {
            Some((low, high)) => value.clamp(low, high),
            None => value,
        }
    }

    pub(crate) fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.cursor = self.text.chars().count();
        cx.notify();
    }

    pub(crate) fn set_number(&mut self, value: u32, cx: &mut Context<Self>) {
        let value = match self.range {
            Some((low, high)) => value.clamp(low, high),
            None => value,
        };
        self.set_text(value.to_string(), cx);
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.enabled = enabled;
        cx.notify();
    }

    fn step(&mut self, by: i64, cx: &mut Context<Self>) {
        if self.enabled {
            let value = (i64::from(self.number()) + by).clamp(0, i64::from(u32::MAX));
            self.set_number(value as u32, cx);
        }
    }

    fn insert(&mut self, new: &str) {
        for character in new.chars() {
            let allowed = match self.range {
                Some(_) => character.is_ascii_digit() && self.text.len() < 9,
                None => !character.is_control(),
            };
            if allowed {
                let at = byte_index(&self.text, self.cursor);
                self.text.insert(at, character);
                self.cursor += 1;
            }
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.enabled {
            return;
        }
        let length = self.text.chars().count();
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "left" => self.cursor = self.cursor.saturating_sub(1),
            "right" => self.cursor = (self.cursor + 1).min(length),
            "home" => self.cursor = 0,
            "end" => self.cursor = length,
            "backspace" if self.cursor > 0 => {
                self.cursor -= 1;
                let at = byte_index(&self.text, self.cursor);
                self.text.remove(at);
            }
            "delete" if self.cursor < length => {
                let at = byte_index(&self.text, self.cursor);
                self.text.remove(at);
            }
            "up" if self.range.is_some() => self.step(1, cx),
            "down" if self.range.is_some() => self.step(-1, cx),
            "v" if keystroke.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.insert(&text);
                }
            }
            _ if !keystroke.modifiers.control && !keystroke.modifiers.platform => {
                if let Some(text) = &keystroke.key_char {
                    self.insert(text);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn byte_index(text: &str, cursor: usize) -> usize {
    text.char_indices()
        .nth(cursor)
        .map_or(text.len(), |(index, _)| index)
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.enabled && self.focus.is_focused(window);
        let text = if focused {
            // Scrolls long text so that the cursor stays in view.
            let skip = self.cursor.saturating_sub(40);
            let at = byte_index(&self.text, self.cursor);
            let start = byte_index(&self.text, skip);
            row()
                .gap_0()
                .child(self.text[start..at].to_string())
                .child(div().w(px(1.)).h(px(CONTROL_HEIGHT - 4.)).bg(rgb(TEXT_COLOR)))
                .child(self.text[at..].to_string())
        } else {
            row().child(self.text.clone())
        };
        let field = div()
            .id(self.id)
            .track_focus(&self.focus)
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .flex()
            .items_center()
            .h(px(CONTROL_HEIGHT + 2. * CONTROL_OVERHANG))
            .my(px(-CONTROL_OVERHANG))
            .px_2()
            .border_1()
            .border_color(rgb(if focused { TITLE_TEXT } else { BORDER }))
            .rounded(px(3.))
            .bg(rgb(CONTROL_BACKGROUND))
            .cursor(CursorStyle::IBeam)
            .child(text)
            .when_some(self.tip, |el, tip| el.tip(tip))
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                if this.range.is_some() && this.focus.is_focused(window) {
                    let delta = f32::from(event.delta.pixel_delta(px(20.)).y);
                    if delta != 0. {
                        this.step(if delta > 0. { 1 } else { -1 }, cx);
                    }
                    cx.stop_propagation();
                }
            }));
        let arrows = self.range.filter(|_| self.arrows).map(|_| {
            let arrow = |id: &'static str, label: &'static str, by: i64| {
                button(id, label)
                    .px_1()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.start_stepping(by, cx)),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.stop_stepping()),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.stop_stepping()),
                    )
                    // In case the release is never seen.
                    .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                        if !hovered {
                            this.stop_stepping();
                        }
                    }))
            };
            row()
                .gap_0()
                .child(arrow("down", "▾", -1))
                .child(arrow("up", "▴", 1))
        });
        row()
            .gap_1()
            .when(!self.enabled, |el| el.opacity(0.5))
            .child(field)
            .children(arrows)
    }
}

/// The settings files of the Qt interface (`QSettings` in INI format). Lines
/// that are not changed are kept as they are.
#[derive(Clone, Default)]
pub(crate) struct Settings {
    lines: Vec<String>,
}

impl Settings {
    pub(crate) fn parse(text: &str) -> Self {
        Settings {
            lines: text.lines().map(String::from).collect(),
        }
    }

    /// A missing file is empty. Other errors are returned, so that settings
    /// which could not be read are never overwritten.
    pub(crate) fn load(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    /// Replaces the file in one step, so that it cannot be left half written.
    pub(crate) fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("conf.new");
        fs::write(&temporary, self.text())?;
        fs::rename(temporary, path)
    }

    pub(crate) fn text(&self) -> String {
        self.lines.join("\n") + "\n"
    }

    /// The line holding `section/key`, or where it would go.
    fn find(&self, name: &str) -> (Option<usize>, Option<usize>) {
        let (section, key) = name.split_once('/').unwrap_or(("General", name));
        let header = format!("[{section}]");
        let Some(start) = self.lines.iter().position(|line| *line == header) else {
            return (None, None);
        };
        let line = self.lines[start + 1..]
            .iter()
            .take_while(|line| !line.starts_with('['))
            .position(|line| line.split_once('=').is_some_and(|(k, _)| k == key));
        (Some(start), line.map(|offset| start + 1 + offset))
    }

    pub(crate) fn get(&self, name: &str) -> Option<String> {
        let line = &self.lines[self.find(name).1?];
        line.split_once('=').map(|(_, value)| unescape(value))
    }

    pub(crate) fn string(&self, name: &str, default: &str) -> String {
        self.get(name).unwrap_or_else(|| default.into())
    }

    pub(crate) fn flag(&self, name: &str, default: bool) -> bool {
        self.get(name).map_or(default, |value| value == "true")
    }

    pub(crate) fn number(&self, name: &str, default: u32) -> u32 {
        self.get(name)
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    }

    pub(crate) fn set(&mut self, name: &str, value: impl ToString) {
        let (section, key) = name.split_once('/').unwrap_or(("General", name));
        let entry = format!("{key}={}", escape(&value.to_string()));
        match self.find(name) {
            (_, Some(line)) => self.lines[line] = entry,
            (Some(start), None) => self.lines.insert(start + 1, entry),
            (None, None) => self.lines.extend([format!("[{section}]"), entry]),
        }
    }
}

/// Writes a value the way `QSettings` does, readable by Qt 5 and Qt 6.
fn escape(value: &str) -> String {
    let quote = value.contains([';', ',', '=']) || value.starts_with(' ') || value.ends_with(' ');
    let mut result = String::new();
    if value.starts_with('@') {
        result.push('@');
    }
    let mut after_hex = false;
    for unit in value.encode_utf16() {
        let character = char::from_u32(u32::from(unit)).filter(char::is_ascii);
        match character {
            Some('"') => result.push_str("\\\""),
            Some('\\') => result.push_str("\\\\"),
            Some('\n') => result.push_str("\\n"),
            Some('\r') => result.push_str("\\r"),
            Some('\t') => result.push_str("\\t"),
            // A hex digit here would be read as part of the previous escape.
            Some(c) if !c.is_control() && !(after_hex && c.is_ascii_hexdigit()) => result.push(c),
            _ => {
                result.push_str(&format!("\\x{unit:x}"));
                after_hex = true;
                continue;
            }
        }
        after_hex = false;
    }
    if quote {
        format!("\"{result}\"")
    } else {
        result
    }
}

fn unescape(value: &str) -> String {
    let mut units: Vec<u16> = Vec::new();
    let mut characters = value.chars().peekable();
    while let Some(mut character) = characters.next() {
        if character == '"' {
            continue;
        }
        if character == '\\' {
            match characters.next() {
                Some('n') => character = '\n',
                Some('r') => character = '\r',
                Some('t') => character = '\t',
                Some('x') => {
                    let mut unit = 0u32;
                    while let Some(digit) = characters.peek().and_then(|c| c.to_digit(16)) {
                        unit = (unit * 16 + digit) & 0xffff;
                        characters.next();
                    }
                    units.push(unit as u16);
                    continue;
                }
                Some(other) => character = other,
                None => break,
            }
        }
        units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
    }
    let text = String::from_utf16_lossy(&units);
    match text.strip_prefix("@@") {
        Some(rest) => format!("@{rest}"),
        None => text,
    }
}

/// What a [`ProfileBox`] asks its page to do.
pub(crate) enum ProfileEvent {
    /// Fill the page from these settings.
    Load(Settings),
    /// Write the page's settings to this file.
    Save(PathBuf),
}

struct Profile {
    /// Percent encoded, as in the file name.
    name: String,
    can_delete: bool,
}

/// The row for choosing, saving and deleting profiles.
pub(crate) struct ProfileBox {
    title: &'static str,
    user_dir: PathBuf,
    system_dir: PathBuf,
    profiles: Vec<Profile>,
    list: Entity<Dropdown>,
    name: Entity<TextField>,
    naming: bool,
}

impl EventEmitter<ProfileEvent> for ProfileBox {}

impl ProfileBox {
    pub(crate) fn new(
        title: &'static str,
        kind: &str,
        settings: &Path,
        cx: &mut Context<Self>,
    ) -> Self {
        let system = option_env!("SSR_SYSTEM_DIR").unwrap_or("/usr/share/simplescreenrecorder");
        let list = cx.new(|_| Dropdown::new("profiles", Vec::new(), None));
        cx.subscribe(&list, |this, _, _: &Picked, cx| this.load_selected(cx))
            .detach();
        let name = cx.new(|cx| TextField::new("profile-name", None, None, cx));
        let mut this = ProfileBox {
            title,
            user_dir: settings.with_file_name(kind),
            system_dir: Path::new(system).join(kind),
            profiles: Vec::new(),
            list,
            name,
            naming: false,
        };
        this.refresh("", cx);
        this
    }

    /// The name of the chosen profile, empty for none.
    pub(crate) fn selected_name(&self, cx: &App) -> String {
        self.selected(cx)
            .map_or_else(String::new, |profile| profile.name.clone())
    }

    fn selected(&self, cx: &App) -> Option<&Profile> {
        let index = self.list.read(cx).selected().checked_sub(1)?;
        self.profiles.get(index)
    }

    /// Reads the list of profiles again and chooses `name`.
    pub(crate) fn refresh(&mut self, name: &str, cx: &mut Context<Self>) {
        self.profiles.clear();
        for (dir, can_delete) in [(&self.system_dir, false), (&self.user_dir, true)] {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "conf") {
                    continue;
                }
                let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                match self.profiles.iter_mut().find(|p| p.name == name) {
                    Some(profile) => profile.can_delete |= can_delete,
                    None => self.profiles.push(Profile {
                        name: name.into(),
                        can_delete,
                    }),
                }
            }
        }
        self.profiles.sort_by(|a, b| a.name.cmp(&b.name));
        let mut items = vec!["(none)".to_string()];
        items.extend(self.profiles.iter().map(|p| percent_decode(&p.name)));
        let index = self.profiles.iter().position(|p| p.name == name);
        self.list.update(cx, |list, cx| {
            list.set_items(items, cx);
            list.select(index.map_or(0, |i| i + 1), cx);
        });
        cx.notify();
    }

    fn file(&self, name: &str) -> PathBuf {
        self.user_dir.join(format!("{name}.conf"))
    }

    fn load_selected(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let name = self.selected_name(cx);
        if name.is_empty() {
            return;
        }
        let mut path = self.file(&name);
        if !path.exists() {
            path = self.system_dir.join(format!("{name}.conf"));
        }
        match fs::read_to_string(&path) {
            Ok(text) => cx.emit(ProfileEvent::Load(Settings::parse(&text))),
            Err(error) => eprintln!("Can't load profile: {error}"),
        }
    }

    /// Asks before running `action`.
    fn confirm(
        &mut self,
        question: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        action: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let answer = window.prompt(PromptLevel::Warning, question, None, &["Yes", "No"], cx);
        cx.spawn(async move |this, cx| {
            if let Ok(0) = answer.await {
                this.update(cx, action).ok();
            }
        })
        .detach();
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = percent_encode(self.name.read(cx).text());
        if name.is_empty() {
            return;
        }
        self.naming = false;
        cx.notify();
        let path = self.file(&name);
        if path.exists() {
            self.confirm(
                "A profile with the same name already exists. Are you sure that you want to replace it?",
                window,
                cx,
                move |_, cx| cx.emit(ProfileEvent::Save(path)),
            );
        } else {
            cx.emit(ProfileEvent::Save(path));
        }
    }
}

impl Render for ProfileBox {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self.selected(cx).map(|p| p.can_delete);
        let save = button("save", "Save")
            .tip("Save the current settings to this profile.")
            .when(chosen.is_none(), |el| el.opacity(0.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                let name = this.selected_name(cx);
                if name.is_empty() {
                    return;
                }
                let path = this.file(&name);
                this.confirm(
                    "Are you sure that you want to overwrite this profile?",
                    window,
                    cx,
                    move |_, cx| cx.emit(ProfileEvent::Save(path)),
                );
            }));
        let new = button("new", "New")
            .tip("Create a new profile with the current settings.")
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.naming = true;
                this.name.update(cx, |name, cx| name.set_text("", cx));
                cx.notify();
            }));
        let delete = button("delete", "Delete")
            .tip("Delete this profile.")
            .when(chosen != Some(true), |el| el.opacity(0.5))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if !this.selected(cx).is_some_and(|p| p.can_delete) {
                    return;
                }
                let path = this.file(&this.selected_name(cx));
                this.confirm(
                    "Are you sure that you want to delete this profile?",
                    window,
                    cx,
                    move |this, cx| {
                        if let Err(error) = fs::remove_file(path) {
                            eprintln!("Can't delete profile: {error}");
                        }
                        this.refresh("", cx);
                    },
                );
            }));
        let controls = if self.naming {
            row()
                .child("New name:")
                .child(div().flex_1().min_w_0().child(self.name.clone()))
                .child(button("create", "OK").on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.create(window, cx)),
                ))
                .child(button("cancel-new", "Cancel").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.naming = false;
                        cx.notify();
                    },
                )))
        } else {
            row()
                .child(div().flex_1().min_w_0().child(self.list.clone()))
                .child(save)
                .child(new)
                .child(delete)
        };
        group(self.title).child(controls)
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn percent_decode(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let decoded = (first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match decoded {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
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
    fn values_survive_the_settings_format() {
        for value in ["plain", "a,b=c;d", " spaced ", "@at", "é1 \"q\" \\ \n", "🎥f"] {
            let mut settings = Settings::default();
            settings.set("output/file", value);
            assert_eq!(settings.get("output/file").as_deref(), Some(value));
        }
    }

    #[test]
    fn profile_names_round_trip() {
        let name = "Live Stream (1000kbps)";
        assert_eq!(percent_encode(name), "Live%20Stream%20%281000kbps%29");
        assert_eq!(percent_decode(&percent_encode(name)), name);
    }
}
