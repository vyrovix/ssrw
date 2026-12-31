//! The main window, which shows one page at a time.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{App, Context, Entity, Window, div, prelude::*, px, size};
use gpui_platform::application;

use crate::common::{Settings, hide_tooltip, window_options};
use crate::input::{InputEvent, InputPage};
use crate::output::{OutputEvent, OutputPage};
use crate::record::{RecordEvent, RecordPage, Recording};
use crate::welcome::{Continue, Welcome};

#[derive(Clone, Copy)]
enum Page {
    Welcome,
    Input,
    Output,
    Record,
}

struct Wizard {
    settings: PathBuf,
    page: Page,
    welcome: Entity<Welcome>,
    input: Entity<InputPage>,
    output: Entity<OutputPage>,
    record: Entity<RecordPage>,
}

impl Wizard {
    fn new(settings: PathBuf, version: &'static str, cx: &mut Context<Self>) -> Self {
        let saved = Settings::load(&settings).unwrap_or_default();
        let skip = saved.flag("welcome/skip_page", false);
        let welcome = cx.new(|_| Welcome::new(settings.clone(), version, skip));
        let input = cx.new(|cx| InputPage::new(&settings, &saved, cx));
        let output = cx.new(|cx| OutputPage::new(&settings, &saved, cx));
        let record = cx.new(|cx| RecordPage::new(&saved, cx));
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
        })
        .detach();
        Wizard {
            settings,
            page: if skip { Page::Input } else { Page::Welcome },
            welcome,
            input,
            output,
            record,
        }
    }

    fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        // Its element is about to go away without being left by the pointer.
        hide_tooltip(cx);
        self.save(cx);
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
            Page::Welcome => {}
        }
        self.page = page;
        cx.notify();
    }

    /// Saves the input, output and recording pages. The Welcome page saves itself.
    fn save(&self, cx: &App) {
        let result = Settings::load(&self.settings).and_then(|mut settings| {
            self.input.read(cx).save(&mut settings, cx);
            self.output.read(cx).save(&mut settings, cx);
            self.record.read(cx).save(&mut settings, cx);
            settings.save(&self.settings)
        });
        if let Err(error) = result {
            eprintln!("Could not save the settings: {error}");
        }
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
        }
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
                if let Some(wizard) = closing.borrow_mut().take() {
                    wizard.read(cx).save(cx);
                }
                cx.quit();
            }
        })
        .detach();
        // The window opens at its minimum size.
        let minimum = size(px(480.), px(670.));
        let options = window_options("SimpleScreenRecorder".into(), minimum, minimum, cx);
        cx.open_window(options, move |_, cx| {
            cx.activate(true);
            let view = cx.new(|cx| Wizard::new(settings, version, cx));
            *wizard.borrow_mut() = Some(view.clone());
            view
        })
        .detach_and_log_err(cx);
    });
}
