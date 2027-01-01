//! The main window, which shows one page at a time.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{App, Context, Entity, Pixels, Size, Window, canvas, div, prelude::*, px, size};
use gpui_platform::application;

use crate::common::{
    Settings, footer_button, hide_tooltip, page, scroll_body, tallest, window_options,
};
use crate::done::{DonePage, Restart};
use crate::input::{InputEvent, InputPage};
use crate::output::{OutputEvent, OutputPage};
use crate::record::{RecordEvent, RecordPage, Recording};
use crate::welcome::{Continue, Welcome};

const TITLE: &str = "SimpleScreenRecorder";
const PLATFORM_WARNING: &str = "You are using a non-X11 window system (e.g. Wayland) which is only partially supported by SimpleScreenRecorder. Several features will most likely not work properly, consider choosing a X11/Xorg session at the login screen if you experience issues. SimpleScreenRecorder is able to record Wayland sessions using the PipeWire backend, provided that your Wayland compositor supports it.";
const WINDOW_WIDTH: f32 = 480.;
/// Only for when neither the pages nor the screen could be measured.
const FALLBACK_HEIGHT: f32 = 720.;

/// The minimum size of the window, which is the same for every page so that it
/// does not change size between them. A screen that is too short for the pages
/// gets a window as tall as the screen, and the pages scroll.
fn minimum_size(pages: Pixels, screen_height: Option<Pixels>) -> Size<Pixels> {
    let height = pages.ceil();
    size(
        px(WINDOW_WIDTH),
        screen_height.map_or(height, |screen| height.min(screen)),
    )
}

#[derive(Clone, Copy)]
enum Page {
    Welcome,
    Input,
    Output,
    Record,
    Done,
}

struct Wizard {
    settings: PathBuf,
    page: Page,
    welcome: Entity<Welcome>,
    input: Entity<InputPage>,
    output: Entity<OutputPage>,
    record: Entity<RecordPage>,
    done: Entity<DonePage>,
}

impl Wizard {
    fn new(settings: PathBuf, version: &'static str, cx: &mut Context<Self>) -> Self {
        let saved = Settings::load(&settings).unwrap_or_default();
        let skip = saved.flag("welcome/skip_page", false);
        let welcome = cx.new(|_| Welcome::new(settings.clone(), version, skip));
        let input = cx.new(|cx| InputPage::new(&settings, &saved, cx));
        let output = cx.new(|cx| OutputPage::new(&settings, &saved, cx));
        let record = cx.new(|cx| RecordPage::new(&settings, &saved, cx));
        let done = cx.new(|_| DonePage::default());
        cx.subscribe(&done, |this, _, _: &Restart, cx| {
            let skip = this.welcome.read(cx).skipped();
            this.show(if skip { Page::Input } else { Page::Welcome }, cx)
        })
        .detach();
        cx.subscribe(&welcome, |this, _, _: &Continue, cx| {
            this.show(Page::Input, cx)
        })
        .detach();
        cx.subscribe(&input, |this, _, event: &InputEvent, cx| match event {
            InputEvent::Back => this.show(Page::Welcome, cx),
            InputEvent::Continue => this.show(Page::Output, cx),
        })
        .detach();
        cx.subscribe(&output, |this, _, event: &OutputEvent, cx| match event {
            OutputEvent::Back => this.show(Page::Input, cx),
            OutputEvent::Continue => this.show(Page::Record, cx),
        })
        .detach();
        cx.subscribe(&record, |this, _, event: &RecordEvent, cx| match event {
            RecordEvent::Cancel => this.show(Page::Output, cx),
            RecordEvent::Saved => this.show(Page::Done, cx),
        })
        .detach();
        Wizard {
            settings,
            page: if skip { Page::Input } else { Page::Welcome },
            welcome,
            input,
            output,
            record,
            done,
        }
    }

    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        // Its element is about to go away without being left by the pointer.
        hide_tooltip(cx);
        self.save(cx);
        self.input.update(cx, |input, _| input.hide_marks());
        match page {
            Page::Input => self.input.update(cx, |input, cx| input.refresh(cx)),
            Page::Output => {
                let audio = self.input.read(cx).audio_enabled();
                self.output
                    .update(cx, |output, cx| output.set_audio(audio, cx));
            }
            Page::Record => {
                let input = self.input.read(cx);
                let recording = Recording {
                    size: input.video_size(cx),
                    fixed_area: input.records_fixed_area(cx),
                    file: self.output.read(cx).file(cx),
                };
                self.record
                    .update(cx, |record, cx| record.start(recording, cx));
            }
            Page::Done => {
                let file = self.output.read(cx).file(cx);
                self.done.update(cx, |done, cx| done.set_file(file, cx));
            }
            Page::Welcome => {}
        }
        self.page = page;
        cx.notify();
    }

    /// Saves the input, output and recording pages. The Welcome page saves itself.
    fn save(&self, cx: &App) {
        let result = Settings::update(&self.settings, |settings| {
            self.input.read(cx).save(settings, cx);
            self.output.read(cx).save(settings, cx);
            self.record.read(cx).save(settings, cx);
        });
        if let Err(error) = result {
            eprintln!("Could not save the settings: {error}");
        }
    }
}

/// The height of the window that fits the tallest page. It changes what is
/// chosen on the pages, so they must not be ones that are shown or saved.
fn tallest_page(pages: &Entity<Wizard>, window: &mut Window, cx: &mut App) -> Pixels {
    let width = px(WINDOW_WIDTH);
    let pages = pages.read(cx);
    let welcome = pages.welcome.clone();
    let input = pages.input.clone();
    let output = pages.output.clone();
    let record = pages.record.clone();
    input.update(cx, |input, cx| input.refresh(cx));
    tallest(&welcome, width, window, cx)
        .max(tallest(&input, width, window, cx))
        .max(tallest(&output, width, window, cx))
        .max(tallest(&record, width, window, cx))
}

/// The content of a window that is never shown. The minimum size of a window
/// can only be set when it opens, and text can only be measured in a window, so
/// this one lays out every page first.
struct Measure {
    /// A separate copy of the pages, as measuring changes what is chosen.
    pages: Entity<Wizard>,
    height: Rc<Cell<Option<Pixels>>>,
}

impl Render for Measure {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pages = self.pages.clone();
        let height = self.height.clone();
        canvas(
            move |_, window, cx| height.set(Some(tallest_page(&pages, window, cx))),
            |_, _, _, _| (),
        )
    }
}

impl Render for Wizard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let page = div().size_full();
        match self.page {
            Page::Welcome => page.child(self.welcome.clone()),
            Page::Input => page.child(self.input.clone()),
            Page::Output => page.child(self.output.clone()),
            Page::Record => page.child(self.record.clone()),
            Page::Done => page.child(self.done.clone()),
        }
    }
}

/// The same test as `IsPlatformX11` in `src/Global.hpp`.
fn is_x11() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    match std::env::var("XDG_SESSION_TYPE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "x11" => true,
        "wayland" | "mir" => false,
        _ => set("DISPLAY") && !set("WAYLAND_DISPLAY"),
    }
}

struct PlatformWarning;

impl Render for PlatformWarning {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = div().flex_shrink_0().child(PLATFORM_WARNING);
        let ok = footer_button("ok", "OK")
            .on_click(|_, window, _| window.remove_window());
        page(
            window,
            TITLE.into(),
            scroll_body("platform-warning").child(text),
            ok,
        )
    }
}

/// Starts at the Welcome page, or the input page if Welcome is skipped. Returns
/// once the window is closed, which also closes any other window, such as About.
pub fn run_welcome(settings: PathBuf, version: &'static str) {
    application().run(move |cx: &mut App| {
        // Outlives the window, so that the pages can be saved when it closes.
        let wizard: Rc<RefCell<Option<Entity<Wizard>>>> = Rc::default();
        let closing = wizard.clone();
        cx.on_window_closed(move |cx, _| {
            if !cx
                .windows()
                .iter()
                .any(|w| w.downcast::<Wizard>().is_some())
            {
                // There is none yet while the platform warning is shown.
                let Some(wizard) = closing.borrow_mut().take() else {
                    return;
                };
                wizard.read(cx).save(cx);
                let record = wizard.read(cx).record.clone();
                record.update(cx, |record, _| record.shutdown());
                cx.quit();
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            let measured: Rc<Cell<Option<Pixels>>> = Rc::default();
            let height = measured.clone();
            let saved = settings.clone();
            // Asks for the same decorations as the real window, so that our
            // title bar is measured where we have to draw one.
            let mut options = cx.update(|cx| {
                window_options(TITLE.into(), size(px(1.), px(1.)), size(px(1.), px(1.)), cx)
            });
            options.show = false;
            options.focus = false;
            let measuring = cx
                .open_window(options, move |_, cx| {
                    let pages = cx.new(|cx| Wizard::new(saved, version, cx));
                    cx.new(|_| Measure { pages, height })
                })
                .await
                .map_err(|error| eprintln!("Could not open the window: {error}"))
                .ok();

            // Shown first, and the main window only once it is dismissed. The
            // hidden window above keeps the program running in between.
            if !is_x11() {
                let options = cx.update(|cx| {
                    let size = size(px(WINDOW_WIDTH), px(260.));
                    window_options(TITLE.into(), size, size, cx)
                });
                let warning = cx
                    .open_window(options, |_, cx| {
                        cx.activate(true);
                        cx.new(|_| PlatformWarning)
                    })
                    .await
                    .map_err(|error| eprintln!("Could not open the window: {error}"))
                    .ok();
                if let Some(warning) = warning {
                    // Fails once the window is closed, however that happened.
                    while warning.update(cx, |_, _, _| ()).is_ok() {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                    }
                }
            }

            let options = cx.update(|cx| {
                let screen = cx
                    .primary_display()
                    .or_else(|| cx.displays().into_iter().next())
                    .map(|screen| screen.visible_bounds().size.height);
                // Without a measurement, the screen is the only height known.
                let pages = measured.get().or(screen).unwrap_or(px(FALLBACK_HEIGHT));
                let minimum = minimum_size(pages, screen);
                window_options(TITLE.into(), minimum, minimum, cx)
            });
            cx.open_window(options, move |_, cx| {
                cx.activate(true);
                let view = cx.new(|cx| Wizard::new(settings, version, cx));
                *wizard.borrow_mut() = Some(view.clone());
                view
            })
            .await
            .map_err(|error| {
                eprintln!("Could not open the window: {error}");
                cx.update(|cx| cx.quit());
            })
            .ok();
            // Only now, as closing the last window would quit.
            if let Some(measuring) = measuring {
                measuring
                    .update(cx, |_, window, _| window.remove_window())
                    .map_err(|error| eprintln!("Could not open the window: {error}"))
                    .ok();
            }
        })
        .detach();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_is_no_taller_than_the_screen() {
        assert_eq!(minimum_size(px(700.5), None).height, px(701.));
        assert_eq!(minimum_size(px(700.), Some(px(1080.))).height, px(700.));
        assert_eq!(minimum_size(px(900.), Some(px(720.))).height, px(720.));
    }
}
