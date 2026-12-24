use std::{env, path::PathBuf, process::Command};

fn main() {
    let clean = match env::args().nth(1).as_deref() {
        None | Some("update") => false,
        Some("clean") => true,
        Some(_) => {
            eprintln!("Usage: ssr-translations [update|clean]");
            std::process::exit(2);
        }
    };
    let candidates = ["lupdate-qt6", "lupdate-qt5", "lupdate"];
    let tool = env::var_os("SSR_LUPDATE")
        .map(PathBuf::from)
        .or_else(|| {
            candidates
                .into_iter()
                .find(|candidate| Command::new(*candidate).arg("-version").output().is_ok())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| {
            eprintln!("Qt Linguist lupdate was not found; set SSR_LUPDATE to its path.");
            std::process::exit(1);
        });
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let translations = root.join("src/translations");
    let mut command = Command::new(tool);
    command.current_dir(translations).arg("..");
    if clean {
        command.arg("-no-obsolete");
    }
    let status = command
        .args(["-ts", "@list.txt"])
        .status()
        .unwrap_or_else(|error| {
            eprintln!("failed to execute lupdate: {error}");
            std::process::exit(1);
        });
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
}
