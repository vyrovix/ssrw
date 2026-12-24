mod man_pages;

use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};

fn fail(error: impl std::fmt::Display) -> ! {
    eprintln!("ssr-maintenance: {error}");
    std::process::exit(1);
}
fn copy_file(source: &Path, destination: &Path, mode: u32) -> io::Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, destination)?;
    set_mode(destination, mode)
}
fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}
fn copy_tree(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            copy_file(&entry.path(), &target, 0o644)?;
        }
    }
    Ok(())
}
fn main() {
    let mut args = env::args().skip(1);
    let action = args.next().unwrap_or_else(|| "help".into());
    let prefix = PathBuf::from(args.next().unwrap_or_else(|| "/usr".into()));
    if args.next().is_some() {
        fail("usage: ssr-maintenance [install|uninstall|postinstall] [PREFIX]");
    }
    if action == "help" {
        println!("Usage: ssr-maintenance [install|uninstall|postinstall] [PREFIX]");
        return;
    }
    #[cfg(unix)]
    if unsafe { libc_getuid() } != 0 {
        fail("run this command as root (for example, sudo ssr-maintenance install)");
    }
    let bindir = prefix.join("bin");
    let datadir = prefix.join("share");
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = prefix.join("lib/simplescreenrecorder/installed-files.txt");
    match action.as_str() {
        "install" => {
            let current = env::current_exe().unwrap_or_else(|e| fail(e));
            let build_dir = current
                .parent()
                .unwrap_or_else(|| fail("cannot locate build directory"));
            let mut installed = Vec::new();
            for (name, mode) in [
                ("simplescreenrecorder", 0o755),
                ("ssr-glinject", 0o755),
                ("ssr-maintenance", 0o755),
            ] {
                let source = build_dir.join(name);
                if source.is_file() {
                    let target = bindir.join(name);
                    copy_file(&source, &target, mode).unwrap_or_else(|e| fail(e));
                    installed.push(target);
                }
            }
            if let Some(library) = option_env!("SSR_GLINJECT_LIBRARY") {
                let target = prefix.join("lib/libssr-glinject.so");
                copy_file(Path::new(library), &target, 0o755).unwrap_or_else(|e| fail(e));
                installed.push(target);
            }
            let profiles = datadir.join("simplescreenrecorder/output-profiles");
            copy_tree(&source_root.join("data/output-profiles"), &profiles)
                .unwrap_or_else(|e| fail(e));
            for entry in fs::read_dir(&profiles).unwrap_or_else(|e| fail(e)) {
                if entry.is_ok() {
                    installed.push(entry.unwrap().path());
                }
            }
            let translations = PathBuf::from(env!("SSR_TRANSLATIONS_DIR"));
            if translations.is_dir() {
                let target = datadir.join("simplescreenrecorder/translations");
                copy_tree(&translations, &target).unwrap_or_else(|e| fail(e));
                for entry in fs::read_dir(&target).unwrap_or_else(|e| fail(e)) {
                    if let Ok(entry) = entry {
                        installed.push(entry.path());
                    }
                }
            }
            for (source, target) in [
                (
                    "be.maartenbaert.simplescreenrecorder.desktop",
                    datadir.join("applications/be.maartenbaert.simplescreenrecorder.desktop"),
                ),
                (
                    "be.maartenbaert.simplescreenrecorder.metainfo.xml",
                    datadir.join("metainfo/be.maartenbaert.simplescreenrecorder.metainfo.xml"),
                ),
            ] {
                let target = target;
                copy_file(&source_root.join("data").join(source), &target, 0o644)
                    .unwrap_or_else(|e| fail(e));
                installed.push(target);
            }
            let icons = source_root.join("data/icons");
            for entry in fs::read_dir(icons).unwrap_or_else(|e| fail(e)) {
                let entry = entry.unwrap();
                let name = entry.file_name().to_string_lossy().to_string();
                let dest = if name == "scalable" {
                    datadir.join("icons/hicolor/scalable/apps")
                } else {
                    datadir.join(format!("icons/hicolor/{name}x{name}/apps"))
                };
                copy_tree(&entry.path(), &dest).unwrap_or_else(|e| fail(e));
                for file in fs::read_dir(&dest).unwrap_or_else(|e| fail(e)) {
                    if let Ok(file) = file {
                        installed.push(file.path());
                    }
                }
            }
            let man = datadir.join("man/man1");
            fs::create_dir_all(&man).unwrap_or_else(|e| fail(e));
            for page in man_pages::PAGES {
                let target = man.join(page.file_name());
                fs::write(&target, page.render()).unwrap_or_else(|e| fail(e));
                set_mode(&target, 0o644).unwrap_or_else(|e| fail(e));
                installed.push(target);
            }
            fs::create_dir_all(manifest.parent().unwrap()).unwrap_or_else(|e| fail(e));
            let mut file = fs::File::create(&manifest).unwrap_or_else(|e| fail(e));
            for path in installed {
                writeln!(file, "{}", path.display()).unwrap_or_else(|e| fail(e));
            }
            println!("Installed SimpleScreenRecorder under {}", prefix.display());
        }
        "uninstall" => {
            let contents = fs::read_to_string(&manifest).unwrap_or_else(|e| {
                fail(format!(
                    "cannot read install manifest {}: {e}",
                    manifest.display()
                ))
            });
            for line in contents.lines() {
                let path = Path::new(line);
                if path.is_file() {
                    fs::remove_file(path).unwrap_or_else(|e| fail(e));
                }
            }
            fs::remove_file(&manifest).unwrap_or_else(|e| fail(e));
            println!("Uninstalled files recorded in {}", manifest.display());
        }
        "postinstall" => {
            for (program, args) in [
                ("ldconfig", vec![]),
                ("update-desktop-database", vec!["-q"]),
            ] {
                if Command::new(program).args(args).status().is_err() {
                    eprintln!("warning: {program} is unavailable; skipping");
                }
            }
            let _ = Command::new("gtk-update-icon-cache")
                .args(["-q", "-t", "-f"])
                .arg(datadir.join("icons/hicolor"))
                .status();
        }
        _ => fail("unknown action; expected install, uninstall or postinstall"),
    }
}
#[cfg(unix)]
unsafe fn libc_getuid() -> u32 {
    unsafe extern "C" {
        fn getuid() -> u32;
    }
    unsafe { getuid() }
}
