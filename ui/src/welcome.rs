//! The Welcome page, ported from `src/GUI/PageWelcome.cpp`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use gpui::{
    App, ClickEvent, Context, Image, ImageFormat, SharedString, Window, div, img, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

use crate::about::open_about;
use crate::common::{Control, REPOSITORY_URL, button, frame, link, window_options};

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
            .child(div().child("For more information:").child(link(REPOSITORY_URL)))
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

        let (root, edges) = frame(
            window,
            "SimpleScreenRecorder".into(),
            &[Control::Minimize, Control::Maximize, Control::Close],
        );

        root.child(contents)
            .child(
                button("continue", "→ Continue")
                    .mx_3()
                    .flex_shrink_0()
                    .on_click(|_, window, _| {
                        eprintln!("The input page has not been ported to GPUI yet.");
                        window.remove_window();
                    }),
            )
            // Last, so that the edges lie above the contents.
            .children(edges)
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
        let options = window_options(
            "SimpleScreenRecorder".into(),
            size(px(480.), px(694.)),
            size(px(480.), px(670.)),
            cx,
        );
        cx.open_window(options, move |_, cx| {
            cx.activate(true);
            cx.new(|_| Welcome {
                logo,
                skip,
                settings,
                version,
            })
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
