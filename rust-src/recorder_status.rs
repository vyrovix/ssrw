//! The recorder's latest state, published by the C++ side
//! (`PageRecord::PublishStatus`) for the future GPUI screen to read.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug)]
pub enum State {
    Idle,
    Ready,
    Recording,
    Paused,
}

#[derive(Clone, Copy, Debug)]
pub struct Status {
    pub state: State,
    pub time_us: i64,
    pub bytes: u64,
}

static STATUS: Mutex<Status> = Mutex::new(Status {
    state: State::Idle,
    time_us: 0,
    bytes: 0,
});

pub fn latest() -> Status {
    *STATUS.lock().unwrap()
}

/// `state`: 0 idle, 1 ready, 2 recording, 3 paused.
#[unsafe(no_mangle)]
pub extern "C" fn ssr_publish_status(state: i32, time_us: i64, bytes: u64) {
    let state = match state {
        1 => State::Ready,
        2 => State::Recording,
        3 => State::Paused,
        _ => State::Idle,
    };
    *STATUS.lock().unwrap() = Status {
        state,
        time_us,
        bytes,
    };

    // For testing until a screen reads this.
    if std::env::var_os("SSR_PRINT_STATUS").is_some() {
        let status = latest();
        eprintln!(
            "[status] {:?} time_us={} bytes={}",
            status.state, status.time_us, status.bytes
        );
    }
}
