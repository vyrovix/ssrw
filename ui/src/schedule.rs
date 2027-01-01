//! The recording schedule and its dialog, ported from
//! `src/GUI/DialogRecordSchedule.cpp`.

use std::ffi::{c_char, c_int, c_long};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{App, ClickEvent, Context, Entity, WeakEntity, Window, div, prelude::*, px, size};

use crate::common::{
    FOOTER_HEIGHT, Settings, TextField, area, button, page, row, scroll_body, window_options,
};
use crate::record::RecordPage;

/// `struct tm` of the C library, which knows the local time zone.
#[repr(C)]
#[derive(Clone, Copy)]
struct Tm {
    sec: c_int,
    min: c_int,
    hour: c_int,
    mday: c_int,
    mon: c_int,
    year: c_int,
    wday: c_int,
    yday: c_int,
    isdst: c_int,
    gmtoff: c_long,
    zone: *const c_char,
}

unsafe extern "C" {
    fn localtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
    fn gmtime_r(time: *const c_long, result: *mut Tm) -> *mut Tm;
    fn mktime(time: *mut Tm) -> c_long;
    fn timegm(time: *mut Tm) -> c_long;
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}

/// `yyyy-MM-dd hh:mm:ss`.
fn format(time: i64, utc: bool) -> String {
    let time = time as c_long;
    // All zeros is a valid value of this structure.
    let mut tm: Tm = unsafe { std::mem::zeroed() };
    unsafe {
        if utc {
            gmtime_r(&time, &mut tm);
        } else {
            localtime_r(&time, &mut tm);
        }
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.year + 1900,
        tm.mon + 1,
        tm.mday,
        tm.hour,
        tm.min,
        tm.sec
    )
}

/// The reverse of `format`.
fn parse(text: &str, utc: bool) -> Option<i64> {
    let parts: Vec<c_int> = text
        .split(['-', ' ', ':'])
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [year, month, day, hour, minute, second] = parts[..] else {
        return None;
    };
    let mut tm: Tm = unsafe { std::mem::zeroed() };
    (tm.year, tm.mon, tm.mday) = (year - 1900, month - 1, day);
    (tm.hour, tm.min, tm.sec) = (hour, minute, second);
    // Let the library work out whether summer time applies.
    tm.isdst = -1;
    let time = unsafe { if utc { timegm(&mut tm) } else { mktime(&mut tm) } };
    Some(time as i64)
}

#[derive(Clone)]
pub(crate) struct Entry {
    time: String,
    pause: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Schedule {
    utc: bool,
    entries: Vec<Entry>,
}

impl Schedule {
    pub(crate) fn load(settings: &Settings) -> Self {
        let count = settings.number("record/schedule_num_entries", 0).min(1000);
        let entries = (0..count)
            .map(|i| Entry {
                time: settings.string(&format!("record/schedule_entry{i}_time"), ""),
                pause: settings.string(&format!("record/schedule_entry{i}_action"), "") == "pause",
            })
            .collect();
        Schedule {
            utc: settings.string("record/schedule_time_zone", "") == "utc",
            entries,
        }
    }

    pub(crate) fn save(&self, settings: &mut Settings) {
        let zone = if self.utc { "utc" } else { "local" };
        settings.set("record/schedule_time_zone", zone);
        settings.set("record/schedule_num_entries", self.entries.len());
        for (i, entry) in self.entries.iter().enumerate() {
            let action = if entry.pause { "pause" } else { "start" };
            settings.set(&format!("record/schedule_entry{i}_time"), &entry.time);
            settings.set(&format!("record/schedule_entry{i}_action"), action);
        }
    }

    /// What happens next, and in how many seconds.
    pub(crate) fn next(&self, now: i64) -> Option<(&'static str, i64)> {
        self.entries.iter().find_map(|entry| {
            let time = parse(&entry.time, self.utc)?;
            let action = if entry.pause { "Pause" } else { "Start" };
            (time > now).then_some((action, time - now))
        })
    }
}

struct Row {
    time: Entity<TextField>,
    pause: bool,
}

struct ScheduleDialog {
    owner: WeakEntity<RecordPage>,
    utc: bool,
    rows: Vec<Row>,
}

fn time_field(time: &str, cx: &mut App) -> Entity<TextField> {
    let field = cx.new(|cx| {
        TextField::new("schedule-time", None, Some("yyyy-MM-dd hh:mm:ss"), cx)
    });
    field.update(cx, |field, cx| field.set_text(time, cx));
    field
}

impl ScheduleDialog {
    fn schedule(&self, cx: &App) -> Schedule {
        let entries = self
            .rows
            .iter()
            .map(|row| Entry {
                time: row.time.read(cx).text().to_string(),
                pause: row.pause,
            })
            .collect();
        Schedule {
            utc: self.utc,
            entries,
        }
    }

    /// A copy of the last entry, or else the next full hour but one.
    fn add(&mut self, cx: &mut Context<Self>) {
        let time = match self.rows.last() {
            Some(row) => row.time.read(cx).text().to_string(),
            None => format((now() / 3600 + 2) * 3600, self.utc),
        };
        let time = time_field(&time, cx);
        self.rows.push(Row { time, pause: false });
        cx.notify();
    }
}

impl Render for ScheduleDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zone = if self.utc { "UTC" } else { "Local time" };
        let header = row()
            .child("Time zone:")
            .child(button("zone", zone).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.utc = !this.utc;
                cx.notify();
            })))
            .child(div().flex_1())
            .child(format!("Current time: {}", format(now(), self.utc)));
        let rows = self.rows.iter().enumerate().map(|(i, entry)| {
            let action = if entry.pause { "Pause" } else { "Start" };
            // Each row has its own buttons, so their ids must differ.
            area().id(("entry", i)).child(
                row()
                    .child(div().flex_1().min_w_0().child(entry.time.clone()))
                    .child(button("action", action).on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.rows[i].pause = !this.rows[i].pause;
                            cx.notify();
                        },
                    )))
                    .child(button("up", "↑").on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.rows.swap(i, i.saturating_sub(1));
                            cx.notify();
                        },
                    )))
                    .child(button("down", "↓").on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            let below = (i + 1).min(this.rows.len() - 1);
                            this.rows.swap(i, below);
                            cx.notify();
                        },
                    )))
                    .child(button("remove", "Remove").on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.rows.remove(i);
                            cx.notify();
                        },
                    ))),
            )
        });
        let contents = scroll_body("schedule")
            .child(header)
            .children(rows)
            .child(div().flex().child(
                button("add", "Add")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.add(cx))),
            ));
        let close = button("close", "Close")
            .h(px(FOOTER_HEIGHT))
            .my_0()
            .on_click(|_, window, _| window.remove_window());
        page(window, "Recording schedule".into(), contents, close)
    }
}

/// Opens the dialog. The schedule is handed back however it is closed.
pub(crate) fn open(owner: WeakEntity<RecordPage>, schedule: Schedule, cx: &mut App) {
    let window_size = size(px(520.), px(400.));
    let options = window_options("Recording schedule".into(), window_size, window_size, cx);
    cx.open_window(options, move |_, cx| {
        cx.new(|cx| {
            let rows = schedule
                .entries
                .iter()
                .map(|entry| Row {
                    time: time_field(&entry.time, cx),
                    pause: entry.pause,
                })
                .collect();
            cx.on_release(|this: &mut ScheduleDialog, cx| {
                let schedule = this.schedule(cx);
                this.owner
                    .update(cx, |record, cx| record.set_schedule(schedule, cx))
                    .ok();
            })
            .detach();
            // Keeps the current time current.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            })
            .detach();
            ScheduleDialog {
                owner,
                utc: schedule.utc,
                rows,
            }
        })
    })
    .detach_and_log_err(cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_round_trip_and_past_entries_are_skipped() {
        assert_eq!(format(0, true), "1970-01-01 00:00:00");
        assert_eq!(parse("1970-01-02 00:00:00", true), Some(86400));
        let entry = |time: &str, pause| Entry {
            time: time.into(),
            pause,
        };
        let schedule = Schedule {
            utc: true,
            entries: vec![
                entry("1970-01-01 00:00:10", false),
                entry("1970-01-01 00:01:00", true),
            ],
        };
        assert_eq!(schedule.next(20), Some(("Pause", 40)));
        assert_eq!(schedule.next(60), None);
    }
}
