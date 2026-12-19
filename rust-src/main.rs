\
use std::ffi::CString;
use std::os::raw::{c_char, c_int};

unsafe extern "C" {
    fn ssr_cpp_main(argc: c_int, argv: *mut *mut c_char) -> c_int;
}

fn main() {
    let args: Vec<CString> = std::env::args_os()
        .map(|arg| {
            use std::os::unix::ffi::OsStrExt;
            CString::new(arg.as_os_str().as_bytes())
                .expect("command-line argument contains an interior NUL byte")
        })
        .collect();

    let mut argv: Vec<*mut c_char> = args
        .iter()
        .map(|arg| arg.as_ptr() as *mut c_char)
        .collect();
    argv.push(std::ptr::null_mut());

    let code = unsafe { ssr_cpp_main((args.len()) as c_int, argv.as_mut_ptr()) };
    std::process::exit(code);
}
