//! The recording page, ported from `src/GUI/PageRecord.cpp`. The recorder
//! itself is still part of the Qt interface, so the controls that need it are
//! marked as not ported.

use gpui::{
    ClickEvent, Context, Div, Entity, EventEmitter, PromptLevel, Window, div, prelude::*, px,
};

use crate::common::{
    Dropdown, Heights, Settings, TextField, Tip, alert, button, group, navigation, page, row,
    scroll_body, toggle, unported_button,
};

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
    pub(crate) fn new(saved: &Settings, cx: &mut Context<Self>) -> Self {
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
            field.hide_arrows();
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
        cx.notify();
    }

    /// The schedule is not edited here, so its lines are left as they are.
    pub(crate) fn save(&self, settings: &mut Settings, cx: &gpui::App) {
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
        let enabled = self.hotkey;
        let hotkey = toggle(
            "hotkey",
            "Enable recording hotkey",
            self.hotkey,
            true,
            |this: &mut Self, cx| {
                this.hotkey = !this.hotkey;
                let enabled = this.hotkey;
                this.key.update(cx, |key, cx| key.set_enabled(enabled, cx));
            },
            cx,
        )
        .tip("The recording hotkey is a global keyboard shortcut that can be used to start or pause the recording at any time,\neven when the SimpleScreenRecorder window is not visible. This way you can create recordings without having the\nSimpleScreenRecorder window show up in the final video.");
        let sounds = toggle(
            "sounds",
            "Enable sound notifications",
            self.sound_notifications,
            true,
            |this: &mut Self, _| this.sound_notifications = !this.sound_notifications,
            cx,
        )
        .tip("When enabled, a sound will be played when the recording is started or paused, or when an error occurs.");

        group("Recording")
            .child(unported_button("record", "Start recording"))
            .child(
                row()
                    .child(div().flex_1().child("Schedule: (inactive)"))
                    .child(unported_button("schedule-activate", "Activate schedule"))
                    .child(unported_button("schedule-edit", "Edit schedule")),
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
                        |this: &mut Self, _| this.ctrl = !this.ctrl,
                        cx,
                    ))
                    .child(toggle(
                        "shift",
                        "Shift +",
                        self.shift,
                        enabled,
                        |this: &mut Self, _| this.shift = !this.shift,
                        cx,
                    ))
                    .child(toggle(
                        "alt",
                        "Alt +",
                        self.alt,
                        enabled,
                        |this: &mut Self, _| this.alt = !this.alt,
                        cx,
                    ))
                    .child(toggle(
                        "super",
                        "Super +",
                        self.super_key,
                        enabled,
                        |this: &mut Self, _| this.super_key = !this.super_key,
                        cx,
                    ))
                    .child(div().w(px(60.)).child(self.key.clone())),
            )
    }

    /// The values of a recording that has not started.
    fn information_group(&self, cx: &mut Context<Self>) -> Div {
        // Half the window wide, so the column of labels is narrower than usual.
        let value = |label: &'static str, text: &str| {
            row()
                .child(div().w(px(80.)).flex_shrink_0().child(label))
                .child(div().flex_1().min_w_0().truncate().child(text.to_string()))
        };
        group("Information")
            .child(value("Total time:", "0:00:00"))
            .child(value("FPS in:", "0.00"))
            .child(value("FPS out:", "0.00"))
            .child(value("Size in:", &self.size_in))
            .child(value("Size out:", "?"))
            .child(value("File name:", &self.file_name))
            .child(value("File size:", "0 B"))
            .child(value("Bit rate:", "0 bit/s"))
            .when(self.fixed_area, |el| {
                el.child(
                    toggle(
                        "show-area",
                        "Show recording area",
                        self.show_area,
                        true,
                        |this: &mut Self, _| this.show_area = !this.show_area,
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
            .child(group("Log").child("Recording is not ported to GPUI yet."));
        let footer = navigation(
            button("cancel", "Cancel recording")
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(RecordEvent::Cancel))),
            button("save-recording", "Save recording").on_click(cx.listener(
                |_, _: &ClickEvent, window, cx| {
                    alert(
                        PromptLevel::Info,
                        "You haven't recorded anything, there is nothing to save.",
                        window,
                        cx,
                    );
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
