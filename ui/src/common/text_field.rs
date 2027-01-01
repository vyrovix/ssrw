//! A field for a line of text or a number.

use std::time::Duration;

use gpui::{
    Context, CursorStyle, FocusHandle, KeyDownEvent, MouseButton, ScrollEvent, Task, Window, div,
    prelude::*, px, rgb,
};

use super::controls::button;
use super::layout::row;
use super::theme::{
    BORDER, CONTROL_BACKGROUND, CONTROL_HEIGHT, CONTROL_OVERHANG, TEXT_COLOR, TITLE_TEXT,
};
use super::tooltip::Tip;

/// How long a step button is held before it repeats, and how often it then does.
const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(60);

/// A line of text, or with a range, a number.
pub(crate) struct TextField {
    id: &'static str,
    text: String,
    /// In characters.
    cursor: usize,
    range: Option<(u32, u32)>,
    enabled: bool,
    tip: Option<&'static str>,
    focus: FocusHandle,
    /// Whether a number field has buttons to step it.
    arrows: bool,
    /// Steps the number for as long as one of those buttons is held.
    repeat: Option<Task<()>>,
}

impl TextField {
    pub(crate) fn new(
        id: &'static str,
        range: Option<(u32, u32)>,
        tip: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> Self {
        TextField {
            id,
            text: String::new(),
            cursor: 0,
            range,
            enabled: true,
            tip,
            focus: cx.focus_handle(),
            arrows: false,
            repeat: None,
        }
    }

    /// Adds buttons that step a number. The arrow keys and scroll wheel step
    /// it with or without them.
    pub(crate) fn show_arrows(&mut self) {
        self.arrows = true;
    }

    /// Steps once, then again and again until `stop_stepping`.
    fn start_stepping(&mut self, by: i64, cx: &mut Context<Self>) {
        self.step(by, cx);
        self.repeat = Some(cx.spawn(async move |this, cx| {
            let mut wait = REPEAT_DELAY;
            loop {
                cx.background_executor().timer(wait).await;
                if this.update(cx, |this, cx| this.step(by, cx)).is_err() {
                    break;
                }
                wait = REPEAT_INTERVAL;
            }
        }));
    }

    fn stop_stepping(&mut self) {
        // Dropping the task cancels it.
        self.repeat = None;
    }

    pub(crate) fn is_focused(&self, window: &Window) -> bool {
        self.focus.is_focused(window)
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The value, brought into range.
    pub(crate) fn number(&self) -> u32 {
        let value = self.text.parse().unwrap_or(0);
        match self.range {
            Some((low, high)) => value.clamp(low, high),
            None => value,
        }
    }

    pub(crate) fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.cursor = self.text.chars().count();
        cx.notify();
    }

    pub(crate) fn set_number(&mut self, value: u32, cx: &mut Context<Self>) {
        let value = match self.range {
            Some((low, high)) => value.clamp(low, high),
            None => value,
        };
        self.set_text(value.to_string(), cx);
    }

    pub(crate) fn set_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.enabled = enabled;
        cx.notify();
    }

    fn step(&mut self, by: i64, cx: &mut Context<Self>) {
        if self.enabled {
            let value = (i64::from(self.number()) + by).clamp(0, i64::from(u32::MAX));
            self.set_number(value as u32, cx);
        }
    }

    fn insert(&mut self, new: &str) {
        for character in new.chars() {
            let allowed = match self.range {
                Some(_) => character.is_ascii_digit() && self.text.len() < 9,
                None => !character.is_control(),
            };
            if allowed {
                let at = byte_index(&self.text, self.cursor);
                self.text.insert(at, character);
                self.cursor += 1;
            }
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.enabled {
            return;
        }
        let length = self.text.chars().count();
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "left" => self.cursor = self.cursor.saturating_sub(1),
            "right" => self.cursor = (self.cursor + 1).min(length),
            "home" => self.cursor = 0,
            "end" => self.cursor = length,
            "backspace" if self.cursor > 0 => {
                self.cursor -= 1;
                let at = byte_index(&self.text, self.cursor);
                self.text.remove(at);
            }
            "delete" if self.cursor < length => {
                let at = byte_index(&self.text, self.cursor);
                self.text.remove(at);
            }
            "up" if self.range.is_some() => self.step(1, cx),
            "down" if self.range.is_some() => self.step(-1, cx),
            "v" if keystroke.modifiers.control => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.insert(&text);
                }
            }
            _ if !keystroke.modifiers.control && !keystroke.modifiers.platform => {
                if let Some(text) = &keystroke.key_char {
                    self.insert(text);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

fn byte_index(text: &str, cursor: usize) -> usize {
    text.char_indices()
        .nth(cursor)
        .map_or(text.len(), |(index, _)| index)
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.enabled && self.focus.is_focused(window);
        let text = if focused {
            // Scrolls long text so that the cursor stays in view.
            let skip = self.cursor.saturating_sub(40);
            let at = byte_index(&self.text, self.cursor);
            let start = byte_index(&self.text, skip);
            row()
                .gap_0()
                .child(self.text[start..at].to_string())
                .child(div().w(px(1.)).h(px(CONTROL_HEIGHT - 4.)).bg(rgb(TEXT_COLOR)))
                .child(self.text[at..].to_string())
        } else {
            row().child(self.text.clone())
        };
        let field = div()
            .id(self.id)
            .track_focus(&self.focus)
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .flex()
            .items_center()
            .h(px(CONTROL_HEIGHT + 2. * CONTROL_OVERHANG))
            .my(px(-CONTROL_OVERHANG))
            .px_2()
            .border_1()
            .border_color(rgb(if focused { TITLE_TEXT } else { BORDER }))
            .rounded(px(3.))
            .bg(rgb(CONTROL_BACKGROUND))
            .cursor(CursorStyle::IBeam)
            .child(text)
            .when_some(self.tip, |el, tip| el.tip(tip))
            .on_key_down(cx.listener(Self::key))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                if this.range.is_some() && this.focus.is_focused(window) {
                    let delta = f32::from(event.delta.pixel_delta(px(20.)).y);
                    if delta != 0. {
                        this.step(if delta > 0. { 1 } else { -1 }, cx);
                    }
                    cx.stop_propagation();
                }
            }));
        let arrows = self.range.filter(|_| self.arrows).map(|_| {
            let arrow = |id: &'static str, label: &'static str, by: i64| {
                button(id, label)
                    .px_1()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.start_stepping(by, cx)),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.stop_stepping()),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.stop_stepping()),
                    )
                    // In case the release is never seen.
                    .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                        if !hovered {
                            this.stop_stepping();
                        }
                    }))
            };
            row()
                .gap_0()
                .child(arrow("down", "▾", -1))
                .child(arrow("up", "▴", 1))
        });
        row()
            .gap_1()
            .when(!self.enabled, |el| el.opacity(0.5))
            .child(field)
            .children(arrows)
    }
}
