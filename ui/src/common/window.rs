//! The window itself: its options, title bar, page frame and resize edges.

use gpui::{
    App, Bounds, Context, CursorStyle, Decorations, Div, MouseButton, PathBuilder, Pixels,
    ResizeEdge, SharedString, Size, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, canvas, div, point, prelude::*, px, relative,
    rgb,
};

use super::theme::{
    BACKGROUND, BETWEEN_TITLE_AND_CONTENT, CONTENT_PADDING_BOTTOM, CORNER_RADIUS, LINE_HEIGHT,
    TEXT_COLOR, TEXT_SIZE, TITLE_BUTTON_HOVER, TITLE_BUTTON_SYMBOL, TITLE_PADDING_TOP, TITLE_TEXT,
    WINDOW_PADDING_X,
};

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

/// Opens a window showing the view that `build` makes.
pub(crate) fn open_dialog<V: Render>(
    title: SharedString,
    initial: Size<Pixels>,
    minimum: Size<Pixels>,
    cx: &mut App,
    build: impl FnOnce(&mut Context<V>) -> V + 'static,
) {
    let options = window_options(title, initial, minimum, cx);
    cx.open_window(options, move |_, cx| cx.new(build))
        .detach_and_log_err(cx);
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

#[derive(Clone, Copy)]
enum Control {
    Minimize,
    Maximize,
    Close,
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
