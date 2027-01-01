//! The recording page, ported from `src/GUI/PageRecord.cpp`. The recording is
//! done by a hidden recorder process. The preview is not ported.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{
    ClickEvent, Context, Div, Entity, EventEmitter, PromptLevel, Task, Window, div, prelude::*, px,
};

use crate::common::{
    Dropdown, Heights, Settings, TextField, Tip, alert, button, group, navigation, page, row,
    scroll_body, text_box, toggle, unported_button,
};
use crate::recorder::{Message, Recorder, State};
use crate::schedule::{self, Schedule};

/// How often the recorder is listened to.
const TICK: Duration = Duration::from_millis(200);
const LOG_LINES: usize = 200;

/// The size of the recorded area and the output file, as chosen on the pages
/// before this one.
pub(crate) struct Recording {
    /// Zero where it is only known once the recording starts.
    pub size: [u32; 2],
    /// Only a fixed rectangle can be marked on the screen.
    pub fixed_area: bool,
    pub file: String,
}

pub(crate) enum RecordEvent {
    Cancel,
    Saved,
}

/// What the recorder was told to do before it exits.
#[derive(Clone, Copy, PartialEq)]
enum Ending {
    Save,
    Cancel,
}

impl EventEmitter<RecordEvent> for RecordPage {}

pub(crate) struct RecordPage {
    hotkey: bool,
    /// Only the Qt interface built with ALSA uses this.
    sound_notifications: bool,
    ctrl: bool,
    shift: bool,
    alt: bool,
    super_key: bool,
    /// A to Z, saved as 0 to 25.
    key: Entity<Dropdown>,
    show_area: bool,
    preview_frame_rate: Entity<TextField>,
    size_in: String,
    file_name: String,
    fixed_area: bool,
    settings: PathBuf,
    schedule: Schedule,
    schedule_active: bool,
    recorder: Option<Recorder>,
    state: State,
    /// Whether there is something that could be saved.
    recorded: bool,
    ending: Option<Ending>,
    statistics: HashMap<String, String>,
    log: Vec<String>,
    listening: Option<Task<()>>,
}

/// `h:mm:ss`.
fn duration(seconds: i64) -> String {
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// A number with the largest prefix that keeps it at least one.
fn readable(value: u64, step: f64, prefixes: [&str; 4], unit: &str) -> String {
    let mut scaled = value as f64;
    let mut prefix = "";
    for next in prefixes {
        if scaled < step {
            break;
        }
        scaled /= step;
        prefix = next;
    }
    if prefix.is_empty() {
        format!("{value} {unit}")
    } else {
        format!("{scaled:.1} {prefix}{unit}")
    }
}

/// The file name shown before recording. It is not chosen yet, but a stream is
/// known by its protocol.
fn file_name(file: &str) -> String {
    match file.split_once("://") {
        Some((protocol, _)) => format!("({protocol})"),
        None => "?".into(),
    }
}

impl RecordPage {
    pub(crate) fn new(path: &Path, saved: &Settings, cx: &mut Context<Self>) -> Self {
        let letters = ('A'..='Z').map(String::from).collect();
        let key = cx.new(|_| {
            Dropdown::new(
                "hotkey-key",
                letters,
                Some("The key that you have to press (combined with the given modifiers) to start or pause recording.\nThe program that you are recording will not receive the key press."),
            )
        });
        let preview_frame_rate =
            cx.new(|cx| TextField::new("preview-frame-rate", Some((1, 1000)), None, cx));

        let hotkey = saved.flag("record/hotkey_enable", true);
        let chosen = saved.number("record/hotkey_key", u32::from(b'r' - b'a'));
        key.update(cx, |key, cx| {
            key.select(chosen as usize, cx);
            key.set_enabled(hotkey, cx);
        });
        preview_frame_rate.update(cx, |field, cx| {
            field.set_number(saved.number("record/preview_frame_rate", 10), cx)
        });

        RecordPage {
            hotkey,
            sound_notifications: saved.flag("record/sound_notifications_enable", false),
            ctrl: saved.flag("record/hotkey_ctrl", false),
            shift: saved.flag("record/hotkey_shift", false),
            alt: saved.flag("record/hotkey_alt", false),
            super_key: saved.flag("record/hotkey_super", true),
            key,
            show_area: saved.flag("record/show_recording_area", false),
            preview_frame_rate,
            size_in: "?".into(),
            file_name: "?".into(),
            fixed_area: false,
            settings: path.to_path_buf(),
            schedule: Schedule::load(saved),
            schedule_active: false,
            recorder: None,
            state: State::Idle,
            recorded: false,
            ending: None,
            statistics: HashMap::new(),
            log: Vec::new(),
            listening: None,
        }
    }

    /// Fills the page each time it is shown.
    pub(crate) fn start(&mut self, recording: Recording, cx: &mut Context<Self>) {
        let [width, height] = recording.size;
        self.size_in = if width == 0 && height == 0 {
            "?".into()
        } else {
            format!("{width}x{height}")
        };
        self.file_name = file_name(&recording.file);
        self.fixed_area = recording.fixed_area;
        self.log.clear();
        self.launch(cx);
        cx.notify();
    }

    /// Starts a recorder, which reads the settings as they are now.
    fn launch(&mut self, cx: &mut Context<Self>) {
        self.recorder = None;
        self.state = State::Idle;
        self.recorded = false;
        self.ending = None;
        self.schedule_active = false;
        self.statistics.clear();
        match Recorder::start(&self.settings) {
            Ok(recorder) => self.recorder = Some(recorder),
            Err(error) => {
                self.log.push(format!("Can't start the recorder: {error}"));
                return;
            }
        }
        self.listening = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.listen(cx)).is_err() {
                    break;
                }
            }
        }));
    }

    fn listen(&mut self, cx: &mut Context<Self>) {
        let Some(recorder) = &mut self.recorder else {
            return;
        };
        let exited = recorder.exited();
        for message in recorder.messages() {
            match message {
                Message::Log(line) => self.log.push(line),
                Message::State(state) => {
                    if self.state == State::Idle && state == State::Ready {
                        recorder.send("schedule-deactivate");
                    }
                    self.recorded |= state == State::Recording;
                    self.state = state;
                }
            }
        }
        let excess = self.log.len().saturating_sub(LOG_LINES);
        self.log.drain(..excess);
        let statistics = recorder.statistics();
        if !statistics.is_empty() {
            self.statistics = statistics;
        }
        if exited {
            self.recorder = None;
            self.state = State::Idle;
            self.schedule_active = false;
            self.recorded = false;
            match self.ending.take() {
                Some(Ending::Save) => cx.emit(RecordEvent::Saved),
                Some(Ending::Cancel) => cx.emit(RecordEvent::Cancel),
                None => self.log.push("The recorder has stopped.".into()),
            }
        }
        cx.notify();
    }

    fn end(&mut self, ending: Ending, cx: &mut Context<Self>) {
        let Some(recorder) = &mut self.recorder else {
            if ending == Ending::Cancel {
                cx.emit(RecordEvent::Cancel);
            }
            return;
        };
        self.ending = Some(ending);
        recorder.send(match ending {
            Ending::Save => "record-save",
            Ending::Cancel => "record-cancel",
        });
        recorder.send("quit");
        cx.notify();
    }

    /// For when the window is closed: keeps what has been recorded.
    pub(crate) fn shutdown(&mut self) {
        let Some(mut recorder) = self.recorder.take() else {
            return;
        };
        if self.recorded && self.ending != Some(Ending::Cancel) {
            if self.ending.is_none() {
                recorder.send("record-save");
                recorder.send("quit");
            }
            recorder.wait(None);
        }
    }

    fn record_or_pause(&mut self, cx: &mut Context<Self>) {
        match &mut self.recorder {
            Some(recorder) if self.state == State::Recording => recorder.send("record-pause"),
            Some(recorder) if self.state != State::Idle => recorder.send("record-start"),
            // Still starting.
            Some(_) => {}
            None => self.launch(cx),
        }
    }

    fn toggle_schedule(&mut self, cx: &mut Context<Self>) {
        let Some(recorder) = &mut self.recorder else {
            return;
        };
        if self.state != State::Idle {
            self.schedule_active = !self.schedule_active;
            recorder.send(if self.schedule_active {
                "schedule-activate"
            } else {
                "schedule-deactivate"
            });
            cx.notify();
        }
    }

    /// The recorder only reads the settings when it starts, so they can only be
    /// changed until something has been recorded.
    fn apply(&mut self, cx: &mut Context<Self>) {
        if self.recorder.is_none() || self.recorded || self.ending.is_some() {
            return;
        }
        let result = Settings::load(&self.settings).and_then(|mut settings| {
            self.save(&mut settings, cx);
            settings.save(&self.settings)
        });
        match result {
            Ok(()) => self.launch(cx),
            Err(error) => self.log.push(format!("Could not save the settings: {error}")),
        }
    }

    pub(crate) fn set_schedule(&mut self, schedule: Schedule, cx: &mut Context<Self>) {
        self.schedule = schedule;
        self.apply(cx);
        cx.notify();
    }

    pub(crate) fn save(&self, settings: &mut Settings, cx: &gpui::App) {
        self.schedule.save(settings);
        settings.set("record/hotkey_enable", self.hotkey);
        settings.set("record/hotkey_ctrl", self.ctrl);
        settings.set("record/hotkey_shift", self.shift);
        settings.set("record/hotkey_alt", self.alt);
        settings.set("record/hotkey_super", self.super_key);
        settings.set("record/hotkey_key", self.key.read(cx).selected());
        settings.set(
            "record/sound_notifications_enable",
            self.sound_notifications,
        );
        settings.set("record/show_recording_area", self.show_area);
        settings.set(
            "record/preview_frame_rate",
            self.preview_frame_rate.read(cx).number(),
        );
    }

    fn recording_group(&self, cx: &mut Context<Self>) -> Div {
        // Settings the recorder has already read.
        let unlocked = !self.recorded && self.ending.is_none();
        let enabled = self.hotkey && unlocked;
        let hotkey = toggle(
            "hotkey",
            "Enable recording hotkey",
            self.hotkey,
            unlocked,
            |this: &mut Self, cx| {
                this.hotkey = !this.hotkey;
                let enabled = this.hotkey;
                this.key.update(cx, |key, cx| key.set_enabled(enabled, cx));
                this.apply(cx);
            },
            cx,
        )
        .tip("The recording hotkey is a global keyboard shortcut that can be used to start or pause the recording at any time,\neven when the SimpleScreenRecorder window is not visible. This way you can create recordings without having the\nSimpleScreenRecorder window show up in the final video.");
        let sounds = toggle(
            "sounds",
            "Enable sound notifications",
            self.sound_notifications,
            unlocked,
            |this: &mut Self, cx| {
                this.sound_notifications = !this.sound_notifications;
                this.apply(cx);
            },
            cx,
        )
        .tip("When enabled, a sound will be played when the recording is started or paused, or when an error occurs.");

        let label = if self.state == State::Recording {
            "Pause recording"
        } else {
            "Start recording"
        };
        let status = match self.schedule.next(schedule::now()) {
            _ if !self.schedule_active => "Schedule: (inactive)".to_string(),
            Some((action, seconds)) => format!("Schedule: {action} in {}", duration(seconds)),
            None => "Schedule: (none)".to_string(),
        };
        let activate = if self.schedule_active {
            "Deactivate schedule"
        } else {
            "Activate schedule"
        };

        group("Recording")
            .child(button("record", label).on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| this.record_or_pause(cx)),
            ))
            .child(
                row()
                    .child(div().flex_1().child(status))
                    .child(button("schedule-activate", activate).on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_schedule(cx)),
                    ))
                    .child(
                        button("schedule-edit", "Edit schedule")
                            .when(!unlocked, |el| el.opacity(0.5))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                if !this.recorded && this.ending.is_none() {
                                    let schedule = this.schedule.clone();
                                    schedule::open(cx.weak_entity(), schedule, cx);
                                }
                            })),
                    ),
            )
            .child(row().flex_wrap().child(hotkey).child(sounds))
            .child(
                row()
                    .flex_wrap()
                    // Tight enough to stay on one line in the smallest window.
                    .gap_1()
                    .child("Hotkey:")
                    .child(toggle(
                        "ctrl",
                        "Ctrl +",
                        self.ctrl,
                        enabled,
                        |this: &mut Self, cx| {
                            this.ctrl = !this.ctrl;
                            this.apply(cx);
                        },
                        cx,
                    ))
                    .child(toggle(
                        "shift",
                        "Shift +",
                        self.shift,
                        enabled,
                        |this: &mut Self, cx| {
                            this.shift = !this.shift;
                            this.apply(cx);
                        },
                        cx,
                    ))
                    .child(toggle(
                        "alt",
                        "Alt +",
                        self.alt,
                        enabled,
                        |this: &mut Self, cx| {
                            this.alt = !this.alt;
                            this.apply(cx);
                        },
                        cx,
                    ))
                    .child(toggle(
                        "super",
                        "Super +",
                        self.super_key,
                        enabled,
                        |this: &mut Self, cx| {
                            this.super_key = !this.super_key;
                            this.apply(cx);
                        },
                        cx,
                    ))
                    .child(div().w(px(60.)).child(self.key.clone())),
            )
    }

    /// What the recorder reports, or what is known before it does.
    fn information_group(&self, cx: &mut Context<Self>) -> Div {
        // Half the window wide, so the column of labels is narrower than usual.
        let value = |label: &'static str, text: &str| {
            row()
                .child(div().w(px(80.)).flex_shrink_0().child(label))
                .child(div().flex_1().min_w_0().truncate().child(text.to_string()))
        };
        let get = |key: &str| self.statistics.get(key).map(String::as_str);
        let number = |key: &str| get(key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let rate = |key: &str| get(key).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.);
        let dimensions = |width: &str, height: &str| match (number(width), number(height)) {
            (0, 0) => None,
            (width, height) => Some(format!("{width}x{height}")),
        };
        let size_in = dimensions("size_in_width", "size_in_height");
        let size_out = dimensions("size_out_width", "size_out_height");
        group("Information")
            .child(value("Total time:", &duration(number("total_time") as i64 / 1_000_000)))
            .child(value("FPS in:", &format!("{:.2}", rate("frame_rate_in"))))
            .child(value("FPS out:", &format!("{:.2}", rate("frame_rate_out"))))
            .child(value("Size in:", size_in.as_deref().unwrap_or(&self.size_in)))
            .child(value("Size out:", size_out.as_deref().unwrap_or("?")))
            .child(value("File name:", get("file_name").unwrap_or(&self.file_name)))
            .child(value(
                "File size:",
                &readable(number("file_size"), 1024., ["Ki", "Mi", "Gi", "Ti"], "B"),
            ))
            .child(value(
                "Bit rate:",
                &readable(number("bit_rate"), 1000., ["k", "M", "G", "T"], "bit/s"),
            ))
            .when(self.fixed_area, |el| {
                el.child(
                    toggle(
                        "show-area",
                        "Show recording area",
                        self.show_area,
                        !self.recorded,
                        |this: &mut Self, cx| {
                            this.show_area = !this.show_area;
                            this.apply(cx);
                        },
                        cx,
                    )
                    .tip("When enabled, the recorded area is marked on the screen."),
                )
            })
    }

    fn preview_group(&self) -> Div {
        group("Preview")
            .child("Preview frame rate:")
            .child(self.preview_frame_rate.clone())
            .child("Note: Previewing requires extra CPU time (especially at high frame rates).")
            .child(unported_button("preview", "Start preview").mt_auto())
    }
}

impl Heights for RecordPage {
    fn options(&self) -> Vec<usize> {
        // Whether the recorded area can be shown.
        vec![2]
    }

    fn choose(&mut self, _: usize, choice: usize, cx: &mut Context<Self>) {
        self.fixed_area = choice == 1;
        cx.notify();
    }
}

impl Render for RecordPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let contents = scroll_body("record")
            .child(self.recording_group(cx))
            .child(
                // Information on the left, preview on the right, equally wide.
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_3()
                    .child(self.information_group(cx).flex_1().min_w_0())
                    .child(self.preview_group().flex_1().min_w_0()),
            )
            .child(
                group("Log").child(
                    text_box("log")
                        .h(px(90.))
                        // Newest first, so that it is seen without scrolling.
                        .children(self.log.iter().rev().map(|line| {
                            // Long lines wrap instead of leaving the box.
                            div().w_full().min_w_0().flex_shrink_0().child(line.clone())
                        })),
                ),
            );
        let footer = navigation(
            button("cancel", "Cancel recording").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| {
                    if !this.recorded {
                        this.end(Ending::Cancel, cx);
                        return;
                    }
                    let answer = window.prompt(
                        PromptLevel::Warning,
                        "Are you sure that you want to cancel this recording?",
                        None,
                        &["Yes", "No"],
                        cx,
                    );
                    cx.spawn(async move |this, cx| {
                        if let Ok(0) = answer.await {
                            this.update(cx, |this, cx| this.end(Ending::Cancel, cx)).ok();
                        }
                    })
                    .detach();
                },
            )),
            button("save-recording", "Save recording").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| {
                    if this.recorded {
                        this.end(Ending::Save, cx);
                    } else {
                        alert(
                            PromptLevel::Info,
                            "You haven't recorded anything, there is nothing to save.",
                            window,
                            cx,
                        );
                    }
                },
            )),
        );
        page(window, "SimpleScreenRecorder".into(), contents, footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_streams_have_a_name_before_recording() {
        assert_eq!(file_name("rtmp://host/live"), "(rtmp)");
        assert_eq!(file_name("/home/user/video.mkv"), "?");
    }
}
