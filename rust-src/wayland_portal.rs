//! Asks the desktop portal for screen access. The C++ caller is
//! `src/AV/Input/WaylandInput.cpp`, which must match these declarations.

use std::collections::HashMap;
use std::error::Error;
use std::ffi::{CString, c_char};
use std::os::fd::IntoRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedValue, Value};

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SCREENCAST: &str = "org.freedesktop.portal.ScreenCast";

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Options<'a> = HashMap<&'a str, Value<'a>>;
type Results = HashMap<String, OwnedValue>;

/// An open portal session; dropping it closes the session.
pub struct Session {
    bus: Connection,
    handle: String,
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.handle.is_empty() {
            let _ = self.bus.call_method(
                Some(SERVICE),
                self.handle.as_str(),
                Some("org.freedesktop.portal.Session"),
                "Close",
                &(),
            );
        }
    }
}

#[repr(C)]
pub struct Portal {
    session: *mut Session,
    remote_fd: i32,
    node_id: u32,
    serial: u64,
    cursor_unavailable: bool,
}

fn token() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::Relaxed) + 1;
    format!("ssrw_{}_{count}", std::process::id())
}

/// Calls a portal method and waits for the answer to its request. The answer
/// is subscribed to before the call, so that it cannot be missed.
fn request<B>(bus: &Connection, method: &str, token: &str, body: &B) -> Result<Results>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let name = bus.unique_name().ok_or("not connected to D-Bus")?;
    let sender = name.trim_start_matches(':').replace('.', "_");
    let path = format!("{PATH}/request/{sender}/{token}");
    let proxy: Proxy<'static> = Proxy::new(bus, SERVICE, path, "org.freedesktop.portal.Request")?;
    let mut signals = proxy.receive_signal("Response")?;
    bus.call_method(Some(SERVICE), PATH, Some(SCREENCAST), method, body)?;

    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        if let Some(message) = signals.next() {
            let _ = sender.send(message);
        }
    });
    let message = receiver
        .recv_timeout(Duration::from_secs(120))
        .map_err(|_| "Timed out waiting for the desktop portal.")?;
    let body = message.body();
    let (response, results): (u32, Results) = body.deserialize()?;
    match response {
        0 => Ok(results),
        1 => Err("The screen capture request was cancelled.".into()),
        _ => Err("The desktop portal rejected the request.".into()),
    }
}

fn property(bus: &Connection, name: &str) -> u32 {
    let read = || -> Result<u32> {
        let reply = bus.call_method(
            Some(SERVICE),
            PATH,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(SCREENCAST, name),
        )?;
        let body = reply.body();
        let value: OwnedValue = body.deserialize()?;
        Ok(u32::try_from(value)?)
    };
    read().unwrap_or(1)
}

fn open(record_cursor: bool) -> Result<Portal> {
    let bus = Connection::session()?;
    let version = property(&bus, "version");
    let source_types = property(&bus, "AvailableSourceTypes") & 3; // monitors and windows
    if source_types == 0 {
        return Err("The desktop portal does not expose a monitor or window source.".into());
    }

    let id = token();
    let session_token = token();
    let options: Options = HashMap::from([
        ("handle_token", Value::from(id.as_str())),
        ("session_handle_token", Value::from(session_token.as_str())),
    ]);
    let mut results = request(&bus, "CreateSession", &id, &(options,))?;
    let value = results
        .remove("session_handle")
        .ok_or("The portal returned no session.")?;
    // The portal's original API used a string for this object path.
    let handle = match &*value {
        Value::Str(text) => text.to_string(),
        Value::ObjectPath(path) => path.to_string(),
        _ => return Err("The portal returned an invalid session.".into()),
    };
    let session = Session {
        bus: bus.clone(),
        handle,
    };
    let path = ObjectPath::try_from(session.handle.as_str())?;

    let id = token();
    let mut options: Options = HashMap::from([
        ("handle_token", Value::from(id.as_str())),
        ("types", Value::from(source_types)),
        ("multiple", Value::from(false)),
    ]);
    let mut cursor_unavailable = false;
    if version >= 2 {
        let mode: u32 = if record_cursor { 2 } else { 1 }; // embedded or hidden
        if property(&bus, "AvailableCursorModes") & mode != 0 {
            options.insert("cursor_mode", Value::from(mode));
        } else {
            cursor_unavailable = record_cursor;
        }
    }
    request(&bus, "SelectSources", &id, &(&path, options))?;

    let id = token();
    let options: Options = HashMap::from([("handle_token", Value::from(id.as_str()))]);
    let mut results = request(&bus, "Start", &id, &(&path, "", options))?;
    let streams = results
        .remove("streams")
        .ok_or("The portal returned no PipeWire streams.")?;
    let streams = <Vec<(u32, Results)>>::try_from(streams)?;
    let (node_id, properties) = streams
        .into_iter()
        .next()
        .ok_or("The portal returned no PipeWire streams.")?;
    if node_id == 0 {
        return Err("The portal did not return a valid PipeWire stream.".into());
    }
    let serial = properties
        .get("pipewire-serial")
        .and_then(|value| match &**value {
            Value::U64(serial) => Some(*serial),
            _ => None,
        })
        .unwrap_or(0);

    let options: Options = HashMap::new();
    let reply = bus.call_method(
        Some(SERVICE),
        PATH,
        Some(SCREENCAST),
        "OpenPipeWireRemote",
        &(&path, options),
    )?;
    let body = reply.body();
    let remote: OwnedFd = body.deserialize()?;
    Ok(Portal {
        remote_fd: std::os::fd::OwnedFd::from(remote).into_raw_fd(),
        session: Box::into_raw(Box::new(session)),
        node_id,
        serial,
        cursor_unavailable,
    })
}

/// Returns false and writes a message into `error` on failure.
///
/// # Safety
/// `portal` must be writable, and `error` must hold `size` bytes (at least 1).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_portal_open(
    record_cursor: bool,
    portal: *mut Portal,
    error: *mut c_char,
    size: usize,
) -> bool {
    match open(record_cursor) {
        Ok(result) => {
            unsafe { portal.write(result) };
            true
        }
        Err(failure) => {
            let text = CString::new(failure.to_string()).unwrap_or_default();
            let length = text.as_bytes().len().min(size - 1);
            unsafe {
                std::ptr::copy_nonoverlapping(text.as_ptr(), error, length);
                error.add(length).write(0);
            }
            false
        }
    }
}

/// # Safety
/// `session` must come from `ssr_portal_open` and be closed only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_portal_close(session: *mut Session) {
    if !session.is_null() {
        drop(unsafe { Box::from_raw(session) });
    }
}
