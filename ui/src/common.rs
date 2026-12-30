//! Constants and widgets shared by the windows.

use gpui::{
    App, Bounds, CursorStyle, Decorations, Div, MouseButton, PathBuilder, Pixels, ResizeEdge,
    SharedString, Size, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, canvas, div, point, prelude::*, px, relative, rgb,
};

// Replace PROJECT_URL with SSRWs website if it ever gets one besides its GitHub.
pub(crate) const PROJECT_URL: &str = "https://github.com/vyrovix/ssrw";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/vyrovix/ssrw";
//pub(crate) const UPSTREAM_SOURCE_URL: &str = "https://github.com/MaartenBaert/ssr";
pub(crate) const CORNER_RADIUS: f32 = 5.;
// Every font size in the interface. Line heights follow them.
pub(crate) const TOOLTIP_SIZE: f32 = 14.;
pub(crate) const TEXT_SIZE: f32 = 15.;
pub(crate) const TITLE_SIZE: f32 = 24.;
/// Left and right of both the title bar and the contents.
pub(crate) const WINDOW_PADDING_X: f32 = 12.;
/// Above the title bar.
const TITLE_PADDING_TOP: f32 = 12.;
/// Between the title bar, ours or the system's, and the contents.
const BETWEEN_TITLE_AND_CONTENT: f32 = 12.;
/// Below the contents.
const CONTENT_PADDING_BOTTOM: f32 = 12.;
const BACKGROUND: u32 = 0xf9f8f6;
const TITLE_TEXT: u32 = 0x77767b;

pub(crate) fn link(url: &'static str) -> impl IntoElement {
    div()
        .id(url)
        .text_color(rgb(0x0000ee))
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

/// The background of a window and, where the compositor leaves decorations to
/// us, its title bar. The second value holds the resize edges, which must be
/// added after the contents so that they lie above them.
pub(crate) fn frame(window: &Window, title: SharedString) -> (Div, Vec<Div>) {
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
        .text_color(rgb(0x000000))
        .text_size(px(TEXT_SIZE))
        .line_height(relative(1.2));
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
pub(crate) fn content() -> Div {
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
                    window.paint_path(path, rgb(0x5e5c64));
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
        .hover(|style| style.bg(rgb(0xe6e5e3)))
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
        .h(px(27.))
        .px_2()
        .border_1()
        .border_color(rgb(0xb8b6b3))
        .rounded(px(3.))
        .bg(rgb(0xfefefd))
        .hover(|style| style.bg(rgb(0xf0efed)))
        .cursor_pointer()
        .child(label)
}
