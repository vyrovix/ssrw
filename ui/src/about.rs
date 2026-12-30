//! The About dialog. Translated strings are passed in by the caller, in order:
//! version, version info, "more information", "source code", "uses",
//! Qt line, FFmpeg line, PLTHook line, window title.

use gpui::{
    App, Bounds, Context, Decorations, FontWeight, MouseButton, ResizeEdge, SharedString, TitlebarOptions,
    Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

mod welcome;
pub use welcome::run_welcome;
use welcome::{Control, button, control, resize_handle};

const HOME: &str = "https://www.maartenbaert.be/simplescreenrecorder/";
const SOURCE: &str = "https://github.com/MaartenBaert/ssr";
const NOTICE: &str = "SimpleScreenRecorder is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.";
const LICENSE: &str = include_str!("../../COPYING");

struct About {
    text: Vec<SharedString>,
}

fn link(url: &'static str) -> impl IntoElement {
    div()
        .id(url)
        .text_color(rgb(0x0000ee))
        .underline()
        .cursor_pointer()
        .child(url)
        .on_click(move |_, _, cx| cx.open_url(url))
}

impl Render for About {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = |i: usize| self.text.get(i).cloned().unwrap_or_default();
        let body = div()
            .id("body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px_3()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::BOLD)
                    .child(format!("SimpleScreenRecorder {}", text(0))),
            )
            .child("Copyright © 2012-2020 Maarten Baert <maarten-baert@hotmail.com>")
            .child(NOTICE)
            .child(div().child(text(2)).child(link(HOME)))
            .child(div().child(text(3)).child(link(SOURCE)))
            .child(text(4))
            .children((5..8).map(|i| div().child(format!("• {}", text(i)))))
            .child(text(1))
            .children(LICENSE.split("\n\n").map(|p| div().child(p)));

        // Where the window draws its own frame: title bar, resize edges and
        // rounded corners, as on the Welcome page.
        let (own_frame, radius) = match window.window_decorations() {
            Decorations::Client { tiling } => {
                (true, if tiling.is_tiled() { px(0.) } else { px(10.) })
            }
            _ => (false, px(0.)),
        };
        let title_bar = own_frame.then(|| {
            div()
                .flex()
                .items_center()
                .mx_3()
                .child(div().w(px(22.)))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_color(rgb(0x77767b))
                        .child(text(8))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
                )
                .child(
                    control("close-window", Control::Close)
                        .on_click(|_, window, _| window.remove_window()),
                )
        });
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

        div()
            .relative()
            .size_full()
            .rounded(radius)
            .flex()
            .flex_col()
            .gap_2()
            .py_3()
            .bg(rgb(0xf9f8f6))
            .text_color(rgb(0x000000))
            .text_size(px(15.))
            .line_height(px(18.))
            .children(title_bar)
            .child(body)
            .child(
                button("close", "Close")
                    .mx_3()
                    .flex_shrink_0()
                    .on_click(|_, window, _| window.remove_window()),
            )
            .children(edges.into_iter().filter(|_| own_frame).map(resize_handle))
    }
}

/// Shows the About window and returns once it is closed.
pub fn run_about(args: Vec<String>) {
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        open_about(args, cx);
    });
}

/// Opens the About window inside a running GPUI application.
pub(crate) fn open_about(args: Vec<String>, cx: &mut App) {
    let text: Vec<SharedString> = args.into_iter().map(Into::into).collect();
    let title = text.get(8).cloned().unwrap_or_default();
    let bounds = Bounds::centered(None, size(px(700.), px(560.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(title),
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Server),
        window_min_size: Some(size(px(480.), px(400.))),
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    cx.open_window(options, |_, cx| {
        cx.activate(true);
        cx.new(|_| About { text })
    })
    .detach_and_log_err(cx);
}
