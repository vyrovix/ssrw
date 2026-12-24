use std::{env, os::unix::process::CommandExt, process::Command};

fn usage() {
    eprintln!("Usage: ssr-glinject [OPTIONS] [--] COMMAND [ARGUMENTS...]");
    eprintln!("Options: --help, --hook-debug, --hook-advanced, --glx-debug,");
    eprintln!("         --relax-permissions, --channel=CHANNEL");
}
fn main() {
    let mut hook_debug = "0";
    let mut hook_advanced = "0";
    let mut glx_debug = "0";
    let mut relax_permissions = "0";
    let mut channel: Option<String> = None;
    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg) = args.peek() {
        let value = arg.to_string_lossy().into_owned();
        match value.as_str() {
            "--" => {
                args.next();
                break;
            }
            "--help" => {
                usage();
                return;
            }
            "--hook-debug" => {
                hook_debug = "1";
                args.next();
            }
            "--hook-advanced" => {
                hook_advanced = "1";
                args.next();
            }
            "--glx-debug" => {
                glx_debug = "1";
                args.next();
            }
            "--relax-permissions" => {
                relax_permissions = "1";
                args.next();
            }
            _ if value.starts_with("--channel=") => {
                channel = Some(value["--channel=".len()..].to_owned());
                args.next();
            }
            _ if value.starts_with('-') => {
                eprintln!("ssr-glinject: unknown option '{value}'");
                usage();
                std::process::exit(2);
            }
            _ => break,
        }
    }
    let Some(program) = args.next() else {
        eprintln!("ssr-glinject: no command specified");
        usage();
        std::process::exit(2);
    };
    let mut preload = env::var_os("LD_PRELOAD").unwrap_or_default();
    if !preload.is_empty() {
        preload.push(":");
    }
    preload.push("libssr-glinject.so");
    eprintln!("ssr-glinject: LD_PRELOAD = {}", preload.to_string_lossy());
    let mut command = Command::new(&program);
    command
        .args(args)
        .env("LD_PRELOAD", preload)
        .env("SSR_HOOK_DEBUG", hook_debug)
        .env("SSR_HOOK_ADVANCED", hook_advanced)
        .env("SSR_GLX_DEBUG", glx_debug)
        .env("SSR_STREAM_RELAX_PERMISSIONS", relax_permissions);
    if let Some(channel) = channel {
        command.env("SSR_CHANNEL", channel);
    }
    let error = command.exec();
    eprintln!(
        "ssr-glinject: failed to execute '{}': {error}",
        program.to_string_lossy()
    );
    std::process::exit(127);
}
