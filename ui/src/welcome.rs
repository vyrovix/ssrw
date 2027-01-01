//! The Welcome page, ported from `src/GUI/PageWelcome.cpp`.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{ClickEvent, Context, EventEmitter, Image, ImageFormat, Window, div, img, prelude::*, px};

use crate::about::open_about;
use crate::common::{
    Heights, REPOSITORY_URL, Settings, Tip, WINDOW_PADDING_X, body, button, checkbox,
    footer_button, link, page,
};

pub(crate) struct Welcome {
    logo: Arc<Image>,
    skip: bool,
    settings: PathBuf,
    version: &'static str,
}

/// Asks the window to show the input page.
pub(crate) struct Continue;

impl EventEmitter<Continue> for Welcome {}

impl Welcome {
    pub(crate) fn new(settings: PathBuf, version: &'static str, skip: bool) -> Self {
        let logo = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../data/resources/header.png").to_vec(),
        ));
        Welcome {
            logo,
            skip,
            settings,
            version,
        }
    }

    /// Whether the input page is the start screen.
    pub(crate) fn skipped(&self) -> bool {
        self.skip
    }

    fn toggle_skip(&mut self) -> io::Result<()> {
        let skip = !self.skip;
        Settings::update(&self.settings, |settings| {
            settings.set("welcome/skip_page", skip)
        })?;
        self.skip = skip;
        Ok(())
    }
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

impl Heights for Welcome {
    fn options(&self) -> Vec<usize> {
        Vec::new()
    }

    fn choose(&mut self, _: usize, _: usize, _: &mut Context<Self>) {}
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The file is 440x290: a 400x250 picture inside 20 px of soft shadow,
        // which is clipped away.
        let viewport = window.viewport_size();
        let width_limit = (f32::from(viewport.width) - 2. * WINDOW_PADDING_X) / 400.;
        let height_limit = (f32::from(viewport.height) - 350.) / 250.;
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

        let contents = body()
            // Keeps what does not fit from being drawn over the footer.
            .overflow_hidden()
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
                checkbox("skip", "Skip this page next time", self.skip)
                    .tip(
                        "Go directly to the input page when the program is started.")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        if let Err(error) = this.toggle_skip() {
                            eprintln!("Could not save the settings: {error}");
                        }
                        cx.notify();
                    })),
            );

        let proceed = footer_button("continue", "→ Continue")
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Continue)));

        page(window, "SimpleScreenRecorder".into(), contents, proceed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_page_leaves_other_settings_alone() {
        let text = "[input]\nskip_page=no\n\n[welcome]\nskip_page=false\n";
        let mut settings = Settings::parse(text);
        settings.set("welcome/skip_page", true);
        assert_eq!(settings.text(), text.replace("=false", "=true"));
        let mut empty = Settings::default();
        empty.set("welcome/skip_page", true);
        assert_eq!(empty.text(), "[welcome]\nskip_page=true\n");
    }
}
