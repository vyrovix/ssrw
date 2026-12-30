//! The Welcome page, ported from `src/GUI/PageWelcome.cpp`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use gpui::{
    App, Bounds, ClickEvent, Context, CursorStyle, Decorations, Image, ImageFormat, MouseButton, PathBuilder,
    ResizeEdge, SharedString,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions, canvas, div, img, point, prelude::*, px, rgb, size,
};
use gpui_platform::application;

use crate::{link, open_about};

const HOME: &str = "https://github.com/vyrovix/ssrw";

struct Welcome {
    logo: Arc<Image>,
    skip: bool,
    settings: PathBuf,
    version: &'static str,
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The transparent padding keeps the text clear of the mouse pointer.
        let text_box = div()
            .px_1()
            .py(px(2.))
            .text_size(px(12.))
            .line_height(px(15.))
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(0x77767b))
            .bg(rgb(0xffffdc))
            .text_color(rgb(0x000000))
            .child(self.0.clone());
        div().pt(px(22.)).pl(px(14.)).child(text_box)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Control {
    Minimize,
    Maximize,
    Close,
}

/// A title bar button whose symbol is drawn, so that all three match.
pub(crate) fn control(id: &'static str, kind: Control) -> gpui::Stateful<gpui::Div> {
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
}

/// An invisible strip along an edge or corner that resizes the window.
pub(crate) fn resize_handle(edge: ResizeEdge) -> gpui::Div {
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

/// Reads `welcome/skip_page` from the Qt settings file.
fn read_skip(text: &str) -> bool {
    let mut section = "";
    for line in text.lines() {
        if line.starts_with('[') {
            section = line;
        } else if section == "[welcome]" {
            if let Some(value) = line.strip_prefix("skip_page=") {
                return value == "true";
            }
        }
    }
    false
}

/// Returns the settings with only `welcome/skip_page` changed.
fn write_skip(text: &str, skip: bool) -> String {
    let entry = format!("skip_page={skip}");
    let mut lines: Vec<&str> = text.lines().collect();
    match lines.iter().position(|line| *line == "[welcome]") {
        Some(start) => {
            let existing = lines[start + 1..]
                .iter()
                .take_while(|line| !line.starts_with('['))
                .position(|line| line.starts_with("skip_page="));
            match existing {
                Some(offset) => lines[start + 1 + offset] = &entry,
                None => lines.insert(start + 1, &entry),
            }
        }
        None => lines.extend(["[welcome]", entry.as_str()]),
    }
    lines.join("\n") + "\n"
}

fn save_skip(path: &Path, skip: bool) -> io::Result<()> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        // Never overwrite settings that could not be read.
        Err(error) => return Err(error),
    };
    // Replace the file in one step, so that it cannot be left half written.
    let temporary = path.with_extension("conf.new");
    fs::write(&temporary, write_skip(&text, skip))?;
    fs::rename(temporary, path)
}

fn about_text(version: &str) -> Vec<String> {
    [
        version,
        "",
        "For more information:",
        "The source code of this program can be found at:",
        "This program uses:",
        "GPUI for the graphical user interface",
        "FFmpeg for video/audio encoding",
        "PLTHook for hooking system functions for OpenGL recording",
        "About SimpleScreenRecorder",
    ]
    .map(String::from)
    .to_vec()
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The file is 440x290: a 400x250 picture inside 20 px of soft shadow,
        // which is clipped away.
        let viewport = window.viewport_size();
        let width_limit = (f32::from(viewport.width) - 24.) / 400.;
        let height_limit = (f32::from(viewport.height) - 354.) / 250.;
        let scale = width_limit.min(height_limit).max(0.);
        let picture = div()
            .relative()
            .overflow_hidden()
            .flex_shrink_0()
            .mx_auto()
            .w(px(400. * scale))
            .h(px(250. * scale))
            .child(
                img(self.logo.clone())
                    .absolute()
                    .left(px(-20. * scale))
                    .top(px(-20. * scale))
                    .w(px(440. * scale))
                    .h(px(290. * scale)),
            );

        let contents = div()
            .id("contents")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(12.))
            .px_3()
            .pt_2()
            .child(picture)
            .child("Welcome to SimpleScreenRecorder!")
            .child("Despite the name, this program actually has a lot of options. Don't worry though, there are really just two things that you need to know. One, the default settings are usually fine. If you don't know what something does, just use the default. Two, almost all settings have tooltips. Just hover the mouse over something to find out what it does.")
            .child(div().child("For more information:").child(link(HOME)))
            .child(div().flex().child(
                button("about", "About SimpleScreenRecorder").on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| open_about(about_text(this.version), cx),
                )),
            ))
            .child(
                div()
                    .id("skip")
                    .flex()
                    .gap_2()
                    .cursor_pointer()
                    .items_center()
                    .child(
                        div()
                            .size(px(14.))
                            .flex()
                            .justify_center()
                            .items_center()
                            .border_1()
                            .border_color(rgb(0xb8b6b3))
                            .bg(rgb(0xfefefd))
                            .text_size(px(12.))
                            .child(if self.skip { "✓" } else { "" }),
                    )
                    .child("Skip this page next time")
                    .tooltip(|_, cx| {
                        cx.new(|_| Tooltip("Go directly to the input page when the program is started.".into()))
                            .into()
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        match save_skip(&this.settings, !this.skip) {
                            Ok(()) => this.skip = !this.skip,
                            Err(error) => eprintln!("Could not save the settings: {error}"),
                        }
                        cx.notify();
                    })),
            );

        // Some compositors draw no title bar, leaving nothing to drag the window by.
        let title_bar = matches!(window.window_decorations(), Decorations::Client { .. }).then(|| {
            div()
                .flex()
                .items_center()
                .mx_3()
                .child(div().w(px(66.)))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_color(rgb(0x77767b))
                        .child("SimpleScreenRecorder")
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move()),
                )
                .child(control("minimize", Control::Minimize).on_click(|_, window, _| window.minimize_window()))
                .child(control("maximize", Control::Maximize).on_click(|_, window, _| window.zoom_window()))
                .child(control("close", Control::Close).on_click(|_, window, _| window.remove_window()))
        });

        let handles = if matches!(window.window_decorations(), Decorations::Client { .. }) {
            vec![
                ResizeEdge::Top,
                ResizeEdge::Bottom,
                ResizeEdge::Left,
                ResizeEdge::Right,
                ResizeEdge::TopLeft,
                ResizeEdge::TopRight,
                ResizeEdge::BottomLeft,
                ResizeEdge::BottomRight,
            ]
        } else {
            Vec::new()
        };

        // Round the corners of a window that draws its own frame, unless it is
        // maximized or tiled against an edge.
        let radius = match window.window_decorations() {
            Decorations::Client { tiling } if !tiling.is_tiled() => px(5.),
            _ => px(0.),
        };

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
            .child(contents)
            .child(button("continue", "→ Continue").mx_3().flex_shrink_0().on_click(|_, window, _| {
                eprintln!("The input page has not been ported to GPUI yet.");
                window.remove_window();
            }))
            // Last, so that the edges lie above the contents.
            .children(handles.into_iter().map(resize_handle))
    }
}

/// Shows the Welcome page and returns once all windows are closed.
pub fn run_welcome(settings: PathBuf, version: &'static str) {
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let skip = fs::read_to_string(&settings).is_ok_and(|text| read_skip(&text));
        let logo = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../data/resources/header.png").to_vec(),
        ));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(480.), px(694.)),
                cx,
            ))),
            // Large enough that the page never needs to scroll.
            window_min_size: Some(size(px(480.), px(670.))),
            titlebar: Some(TitlebarOptions {
                title: Some("SimpleScreenRecorder".into()),
                ..Default::default()
            }),
            window_decorations: Some(WindowDecorations::Server),
            is_resizable: true,
            // Lets the area outside the rounded corners show what is behind.
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        cx.open_window(options, move |_, cx| {
            cx.activate(true);
            cx.new(|_| Welcome { logo, skip, settings, version })
        })
        .detach_and_log_err(cx);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_page_leaves_other_settings_alone() {
        let text = "[input]\nskip_page=no\n\n[welcome]\nskip_page=false\n";
        let changed = write_skip(text, true);
        assert_eq!(changed, text.replace("=false", "=true"));
        assert!(read_skip(&changed));
        assert_eq!(write_skip("", true), "[welcome]\nskip_page=true\n");
    }
}
