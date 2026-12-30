//! The About dialog. Translated strings are passed in by the caller, in order:
//! version, version info, "more information", "source code", "uses",
//! Qt line, FFmpeg line, PLTHook line, window title.

use gpui::{App, Context, FontWeight, SharedString, Window, div, prelude::*, px, size};
use gpui_platform::application;

use crate::common::{
    //PROJECT_URL, UPSTREAM_SOURCE_URL, button, frame, link, window_options,
    PROJECT_URL,
    REPOSITORY_URL,
    TITLE_SIZE,
    button,
    content,
    frame,
    link,
    window_options,
};

const NOTICE: &str = "SimpleScreenRecorder is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.";
const LICENSE: &str = include_str!("../../COPYING");

struct About {
    text: Vec<SharedString>,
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
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(format!("SimpleScreenRecorder {}", text(0))),
            )
            .child("Copyright © 2012-2020 Maarten Baert <maarten-baert@hotmail.com>")
            .child(NOTICE)
            .child(div().child(text(2)).child(link(PROJECT_URL)))
            .child(div().child(text(3)).child(link(REPOSITORY_URL)))
            .child(text(4))
            .children((5..8).map(|i| div().child(format!("• {}", text(i)))))
            .child(text(1))
            // Trim each line to remove leading/trailing whitespace (indentation),
            // then rejoin the lines with newlines to preserve the original formatting.
            .child(
                div().w_full().text_center().child(
                    LICENSE
                        .lines()
                        .map(str::trim)
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            );

        let (root, edges) = frame(window, text(8));

        root.child(
            content().child(body).child(
                button("close", "Close")
                    .flex_shrink_0()
                    .on_click(|_, window, _| window.remove_window()),
            ),
        )
        .children(edges)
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
    let options = window_options(
        title,
        size(px(700.), px(560.)),
        size(px(480.), px(400.)),
        cx,
    );
    cx.open_window(options, |_, cx| {
        cx.activate(true);
        cx.new(|_| About { text })
    })
    .detach_and_log_err(cx);
}
