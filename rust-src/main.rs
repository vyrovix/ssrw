use std::ffi::CString;
use std::os::raw::{c_char, c_int};

mod app_paths;
mod record_rules;
mod recorder_status;
mod stdin_commands;
mod wayland_portal;

unsafe extern "C" {
    fn ssr_cpp_main(argc: c_int, argv: *mut *mut c_char) -> c_int;
}

fn main() {
    // The About window runs in its own process, separate from the Qt event loop.
    let mut own_args = std::env::args_os().skip(1);
    if own_args.next().is_some_and(|arg| arg == "--ssr-about") {
        ssr_ui::run_about(
            own_args
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect(),
        );
        return;
    }

    // Preview of the GPUI interface; the Qt interface is still the default.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--gpui")
    {
        match app_paths::settings_path() {
            Some(settings) => ssr_ui::run_welcome(settings, env!("CARGO_PKG_VERSION")),
            None => eprintln!("Can't create the configuration directory."),
        }
        return;
    }

    let args: Vec<CString> = std::env::args_os()
        .map(|arg| {
            use std::os::unix::ffi::OsStrExt;
            CString::new(arg.as_os_str().as_bytes())
                .expect("command-line argument contains an interior NUL byte")
        })
        .collect();

    let mut argv: Vec<*mut c_char> = args.iter().map(|arg| arg.as_ptr() as *mut c_char).collect();
    argv.push(std::ptr::null_mut());

    let code = unsafe { ssr_cpp_main((args.len()) as c_int, argv.as_mut_ptr()) };
    std::process::exit(code);
}
