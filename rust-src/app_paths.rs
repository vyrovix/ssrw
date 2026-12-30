//! Where the application keeps its files. The C++ callers are in
//! `src/common/CommandLineOptions.cpp`, which declares these functions.

use std::ffi::{CStr, CString, OsStr, c_char};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};
use std::{env, fs, ptr};

/// `~/.ssr`, or the XDG directory if only that one exists. Creates it.
fn user_dir(subdir: &[u8]) -> Option<PathBuf> {
    let home = env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    let mut dir = home.join(".ssr");
    if !dir.is_dir() {
        let config = env::var_os("XDG_CONFIG_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        let other = config.join("simplescreenrecorder");
        if other.is_dir() {
            dir = other;
        }
    }
    if !subdir.is_empty() {
        dir.push(OsStr::from_bytes(subdir));
    }
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

pub fn settings_path() -> Option<PathBuf> {
    user_dir(b"").map(|dir| dir.join("settings.conf"))
}

/// Null means that the directory could not be created.
fn to_c(path: Option<PathBuf>) -> *mut c_char {
    path.and_then(|p| CString::new(p.into_os_string().into_vec()).ok())
        .map_or(ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `subdir` must be a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_user_dir(subdir: *const c_char) -> *mut c_char {
    to_c(user_dir(unsafe { CStr::from_ptr(subdir) }.to_bytes()))
}

#[unsafe(no_mangle)]
pub extern "C" fn ssr_settings_file() -> *mut c_char {
    to_c(user_dir(b"").map(|dir| dir.join("settings.conf")))
}

/// Deletes log files last modified before `cutoff`, then names a new one.
///
/// # Safety
/// `timestamp` must be a valid C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_new_log_file(cutoff: i64, timestamp: *const c_char) -> *mut c_char {
    let Some(dir) = user_dir(b"logs") else {
        return ptr::null_mut();
    };
    let cutoff = UNIX_EPOCH + Duration::from_secs(cutoff.max(0) as u64);
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name().as_bytes().to_ascii_lowercase();
        if !name.starts_with(b"log-") || !name.ends_with(b".txt") {
            continue;
        }
        let path = entry.path();
        let old = fs::metadata(&path)
            .is_ok_and(|m| m.is_file() && m.modified().is_ok_and(|time| time < cutoff));
        if old {
            let _ = fs::remove_file(path);
        }
    }
    let timestamp = unsafe { CStr::from_ptr(timestamp) }.to_string_lossy();
    to_c(Some(dir.join(format!("log-{timestamp}.txt"))))
}

#[unsafe(no_mangle)]
pub extern "C" fn ssr_stats_file() -> *mut c_char {
    let id = std::process::id();
    to_c(Some(PathBuf::from(format!(
        "/dev/shm/simplescreenrecorder-stats-{id}"
    ))))
}

/// # Safety
/// `string` must come from one of the functions above, and be freed only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ssr_string_free(string: *mut c_char) {
    if !string.is_null() {
        drop(unsafe { CString::from_raw(string) });
    }
}
