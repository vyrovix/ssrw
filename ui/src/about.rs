//! The About dialog. Translated strings are passed in by the caller, in order:
//! version, version info, "more information", "source code", "uses",
//! Qt line, FFmpeg line, PLTHook line, window title.

use gpui::{
    App, Bounds, Context, Decorations, FontWeight, MouseButton, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowDecorations, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_platform::application;

mod welcome;
pub use welcome::run_welcome;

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
            .gap_3()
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

        // Some compositors (GNOME on Wayland, for one) draw no title bar for us,
        // which would leave nothing to drag the window by.
        let title_bar =
            matches!(window.window_decorations(), Decorations::Client { .. }).then(|| {
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .font_weight(FontWeight::BOLD)
                    .child(text(8))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            });

        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .p_3()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x000000))
            .children(title_bar)
            .child(body)
            .child(
                div()
                    .id("close")
                    .px_6()
                    .py_1()
                    .border_1()
                    .border_color(rgb(0xb8b6b3))
                    .rounded_md()
                    .cursor_pointer()
                    .child("Close")
                    .on_click(|_, window, _| window.remove_window()),
            )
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
        ..Default::default()
    };
    cx.open_window(options, |_, cx| {
        cx.activate(true);
        cx.new(|_| About { text })
    })
    .detach_and_log_err(cx);
}
