//! Reads recorder commands from standard input and hands them to the C++ side
//! (`src/GUI/StdinCommands.hpp`, which must be kept in step with this file).

use std::ffi::c_void;
use std::io::{ErrorKind, Read};
use std::sync::{Mutex, Once};

const LINE: i32 = 0;
const CLOSED: i32 = 1;
const FAILED: i32 = 2;

type Callback = unsafe extern "C" fn(*mut c_void, i32, *const u8, usize);

/// The context pointer is stored as an integer so that it can cross threads.
static TARGET: Mutex<Option<(Callback, usize)>> = Mutex::new(None);
static STARTED: Once = Once::new();

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: std::ffi::c_ulong, timeout: i32) -> i32;
}

/// # Safety
/// `callback` must be safe to call from another thread with `context` until
/// `ssr_stdin_stop` returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_stdin_start(callback: Callback, context: *mut c_void) {
    *TARGET.lock().unwrap() = Some((callback, context as usize));
    STARTED.call_once(|| {
        std::thread::spawn(read_commands);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn ssr_stdin_stop() {
    *TARGET.lock().unwrap() = None;
}

fn send(kind: i32, line: &[u8]) {
    // The lock is held during the call, so stopping waits for it to finish.
    let target = TARGET.lock().unwrap();
    if let Some((callback, context)) = *target {
        unsafe { callback(context as *mut c_void, kind, line.as_ptr(), line.len()) };
    }
}

fn read_commands() {
    let mut pending: Vec<u8> = Vec::new();
    // At least as large as the standard library's buffer, so that nothing is
    // held back where `poll` cannot see it.
    let mut buffer = [0u8; 8192];
    loop {
        // Wait for data before reading: a blocking read from a background job
        // would stop the whole program (SIGTTIN).
        let mut fds = PollFd {
            fd: 0,
            events: 1, /* POLLIN */
            revents: 0,
        };
        if unsafe { poll(&mut fds, 1, -1) } < 0 {
            if std::io::Error::last_os_error().kind() == ErrorKind::Interrupted {
                continue;
            }
            return send(FAILED, b"");
        }
        match std::io::stdin().read(&mut buffer) {
            Ok(0) => return send(CLOSED, b""),
            Ok(count) => pending.extend_from_slice(&buffer[..count]),
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) => {}
            Err(_) => return send(FAILED, b""),
        }
        while let Some(end) = pending.iter().position(|&byte| byte == b'\n') {
            send(LINE, &pending[..end]);
            pending.drain(..=end);
        }
    }
}
