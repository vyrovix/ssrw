use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn enabled(name: &str, default: bool) -> bool {
    env::var(name)
        .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(default)
}

// Optional backends are auto-detected when their override is unset. An
// explicit `WITH_* = 1` makes the dependency mandatory, while `WITH_* = 0`
// disables probing and support entirely.
fn feature_override(name: &str) -> Option<bool> {
    env::var(name).ok().map(|value| {
        matches!(
            value.to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}
fn version_matches_qt(output: &str, major: &str) -> bool {
    let prefix = format!("{major}.");
    output
        .split(|character: char| !(character.is_ascii_digit() || character == '.'))
        .any(|token| token.starts_with(&prefix))
}

fn qt_tool_has_version(path: &Path, major: &str) -> bool {
    for argument in ["--version", "-v", "-version"] {
        let Ok(output) = Command::new(path).arg(argument).output() else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if version_matches_qt(&format!("{stdout}\n{stderr}"), major) {
            return true;
        }
    }
    false
}

fn add_qt_tool_dir(directories: &mut Vec<PathBuf>, value: &str) {
    let directory = PathBuf::from(value.trim());
    if !value.trim().is_empty() && directory.is_dir() && !directories.contains(&directory) {
        directories.push(directory);
    }
}

fn query_qt_tool_dirs(
    directories: &mut Vec<PathBuf>,
    program: &str,
    query_flag: &str,
    major: &str,
) {
    let Ok(version) = Command::new(program)
        .args([query_flag, "QT_VERSION"])
        .output()
    else {
        return;
    };
    if !version.status.success()
        || !version_matches_qt(&String::from_utf8_lossy(&version.stdout), major)
    {
        return;
    }

    // QT_HOST_LIBEXECS is the canonical Qt location for build-time tools such
    // as moc and rcc. QT_HOST_BINS is also checked for older Qt installations.
    for variable in ["QT_HOST_LIBEXECS", "QT_HOST_BINS"] {
        if let Ok(output) = Command::new(program).args([query_flag, variable]).output() {
            if output.status.success() {
                add_qt_tool_dir(directories, &String::from_utf8_lossy(&output.stdout));
            }
        }
    }
}

fn qt_tool_dirs(major: &str, library_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let qt_directory = format!("qt{major}");
    let mut directories = Vec::new();

    // Explicit host-tool locations take priority. This is useful for custom
    // Qt prefixes and cross-compilation setups.
    for variable in ["SSR_QT_TOOLS_DIR", "QT_HOST_LIBEXECS", "QT_HOST_BINS"] {
        if let Some(value) = env::var_os(variable) {
            for directory in env::split_paths(&value) {
                if directory.is_dir() && !directories.contains(&directory) {
                    directories.push(directory);
                }
            }
        }
    }

    // Ask the matching Qt installation for its own host-tool directories.
    // Generic qtpaths/qmake are accepted only when their reported Qt major
    // version matches the Widgets library selected through pkg-config.
    let (qtpaths, qmake): (&[&str], &[&str]) = if major == "6" {
        (
            &["qtpaths6", "qtpaths-qt6", "qtpaths"],
            &["qmake6", "qmake-qt6", "qmake"],
        )
    } else {
        (
            &["qtpaths5", "qtpaths-qt5", "qtpaths"],
            &["qmake5", "qmake-qt5", "qmake"],
        )
    };
    for program in qtpaths {
        query_qt_tool_dirs(&mut directories, program, "--query", major);
    }
    for program in qmake {
        query_qt_tool_dirs(&mut directories, program, "-query", major);
    }

    // Derive paths from the Qt library directory reported by pkg-config.
    // This covers multiarch and Gentoo's /usr/lib64/qt6/libexec layout.
    for library_dir in library_dirs {
        for suffix in [
            format!("{qt_directory}/libexec"),
            format!("{qt_directory}/bin"),
            qt_directory.clone(),
        ] {
            add_qt_tool_dir(
                &mut directories,
                &library_dir.join(suffix).to_string_lossy(),
            );
        }
    }

    // Common distribution prefixes. Qt 6 moved build tools into libexec;
    // Qt 5 commonly keeps them in its versioned bin directory.
    for prefix in [
        "/usr/lib64",
        "/usr/lib",
        "/usr/local/lib64",
        "/usr/local/lib",
    ] {
        for suffix in [
            format!("{qt_directory}/libexec"),
            format!("{qt_directory}/bin"),
            qt_directory.clone(),
        ] {
            add_qt_tool_dir(
                &mut directories,
                &Path::new(prefix).join(suffix).to_string_lossy(),
            );
        }
    }
    for directory in [
        PathBuf::from(format!("/usr/{qt_directory}/libexec")),
        PathBuf::from(format!("/usr/{qt_directory}/bin")),
    ] {
        if directory.is_dir() && !directories.contains(&directory) {
            directories.push(directory);
        }
    }

    directories
}

fn find_qt_tool(
    name: &str,
    candidates: &[&str],
    major: &str,
    directories: &[PathBuf],
) -> Option<PathBuf> {
    if let Ok(value) = env::var(name) {
        if !value.trim().is_empty() {
            return Some(value.into());
        }
    }

    // Search discovered Qt-specific directories before PATH. A system may
    // have Qt 5 and Qt 6 installed side-by-side, with an unversioned `moc`
    // symlink that points to the other version.
    for directory in directories {
        for candidate in candidates {
            let path = directory.join(candidate);
            if qt_tool_has_version(&path, major) {
                return Some(path);
            }
        }
    }
    for candidate in candidates {
        let path = Path::new(candidate);
        if qt_tool_has_version(path, major) {
            return Some(path.to_path_buf());
        }
    }
    None
}

fn tool(name: &str, candidates: &[&str], major: &str, directories: &[PathBuf]) -> PathBuf {
    find_qt_tool(name, candidates, major, directories).unwrap_or_else(|| {
        let searched = directories
            .iter()
            .map(|directory| directory.display().to_string())
            .collect::<Vec<_>>()
            .join(":");
        panic!(
            "Required Qt {major} tool not found (set {name} or SSR_QT_TOOLS_DIR; searched PATH and: {searched}; candidates: {})",
            candidates.join(", ")
        );
    })
}
fn run(command: &mut Command, description: &str) {
    let status = command
        .status()
        .unwrap_or_else(|e| panic!("failed to run {description}: {e}"));
    if !status.success() {
        panic!("{description} failed with {status}");
    }
}
fn collect_cpp(dir: &Path, output: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
    {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_cpp(&path, output);
        } else if path.extension().is_some_and(|ext| ext == "cpp") {
            output.push(path);
        }
    }
}
fn probe(name: &str, required: bool) -> Option<pkg_config::Library> {
    match pkg_config::Config::new().cargo_metadata(true).probe(name) {
        Ok(lib) => Some(lib),
        Err(error) if required => {
            panic!("Missing required development dependency `{name}`: {error}")
        }
        Err(_) => None,
    }
}
fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=glinject");
    println!("cargo:rerun-if-changed=data/resources/resources.qrc");
    println!("cargo:rerun-if-changed=data/resources");
    println!("cargo:rerun-if-env-changed=SSR_SYSTEM_DIR");
    for key in [
        "WITH_ALSA",
        "WITH_PULSEAUDIO",
        "WITH_JACK",
        "WITH_PIPEWIRE",
        "WITH_WAYLAND",
        "WITH_V4L2",
        "WITH_OPENGL_RECORDING",
        "WITH_GLINJECT",
        "ENABLE_X86_ASM",
        "ENABLE_FFMPEG_VERSIONS",
        "ENABLE_JACK_METADATA",
        "SSR_MOC",
        "SSR_RCC",
        "SSR_LRELEASE",
        "SSR_QT_TOOLS_DIR",
        "QT_HOST_LIBEXECS",
        "QT_HOST_BINS",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let qt = if pkg_config::Config::new().probe("Qt6Widgets").is_ok() {
        "Qt6Widgets"
    } else if pkg_config::Config::new().probe("Qt5Widgets").is_ok() {
        "Qt5Widgets"
    } else {
        panic!(
            "Qt 6 or Qt 5 development files are required (Qt4 is no longer supported by this Rust build)"
        );
    };
    let mut libraries = Vec::new();
    let mut found = std::collections::HashSet::new();

    // These dependencies are always required for the application itself.
    let mut qt_library_dirs = Vec::new();
    for name in [
        "libavformat",
        "libavcodec",
        "libavutil",
        "libswscale",
        qt,
        "x11",
        "xext",
        "xfixes",
        "xi",
        "xinerama",
    ] {
        let lib =
            probe(name, true).expect("required dependency probe unexpectedly returned no library");
        if name == qt {
            qt_library_dirs.extend(lib.link_paths.iter().cloned());
        }
        found.insert(name.to_owned());
        libraries.push(lib);
    }

    // Audio backends are optional. Unset overrides mean auto-detect; only an
    // explicit opt-in turns a missing development package into a hard error.
    for (name, setting) in [
        ("alsa", "WITH_ALSA"),
        ("libpulse", "WITH_PULSEAUDIO"),
        ("jack", "WITH_JACK"),
        ("libpipewire-0.3", "WITH_PIPEWIRE"),
        ("libspa-0.2", "WITH_PIPEWIRE"),
        // V4L2 uses libv4l2's wrapper functions (v4l2_open/ioctl/close),
        // not just the Linux kernel UAPI headers. Probe and link it just like
        // the other optional backends so the final Rust link includes -lv4l2.
        ("libv4l2", "WITH_V4L2"),
    ] {
        match feature_override(setting) {
            Some(false) => continue,
            Some(true) => {
                let lib = probe(name, true)
                    .expect("required optional dependency probe returned no library");
                found.insert(name.to_owned());
                libraries.push(lib);
            }
            None => {
                if let Some(lib) = probe(name, false) {
                    found.insert(name.to_owned());
                    libraries.push(lib);
                }
            }
        }
    }
    if qt == "Qt5Widgets" {
        if let Some(lib) = probe("Qt5X11Extras", true) {
            libraries.push(lib);
        }
    }
    let use_alsa = enabled("WITH_ALSA", true) && found.contains("alsa");
    let use_pulse = enabled("WITH_PULSEAUDIO", true) && found.contains("libpulse");
    let use_jack = enabled("WITH_JACK", true) && found.contains("jack");
    let use_pipewire = enabled("WITH_PIPEWIRE", true)
        && found.contains("libpipewire-0.3")
        && found.contains("libspa-0.2");
    let use_v4l2 = enabled("WITH_V4L2", true) && found.contains("libv4l2");

    // Wayland screen capture uses the XDG Desktop Portal over Qt D-Bus and
    // receives frames over the restricted PipeWire remote provided by the
    // ScreenCast portal. Keep it optional and only enable it when both
    // PipeWire and the matching Qt D-Bus module are available.
    let qt_dbus = if qt == "Qt6Widgets" {
        "Qt6DBus"
    } else {
        "Qt5DBus"
    };
    let wayland_requested = enabled("WITH_WAYLAND", true);
    let qt_dbus_lib = if wayland_requested && use_pipewire {
        probe(qt_dbus, feature_override("WITH_WAYLAND") == Some(true))
    } else {
        None
    };
    let use_wayland = wayland_requested && use_pipewire && qt_dbus_lib.is_some();
    if let Some(lib) = qt_dbus_lib {
        libraries.push(lib);
    }
    if feature_override("WITH_WAYLAND") == Some(true) && !use_wayland {
        panic!(
            "WITH_WAYLAND=1 requires PipeWire support and the matching {qt_dbus} development package"
        );
    }
    if wayland_requested && use_pipewire && !use_wayland {
        println!(
            "cargo:warning={qt_dbus} development files not found; Wayland screen capture support disabled"
        );
    }
    for (requested, available, name) in [
        (enabled("WITH_ALSA", true), use_alsa, "ALSA"),
        (enabled("WITH_PULSEAUDIO", true), use_pulse, "PulseAudio"),
        (enabled("WITH_JACK", true), use_jack, "JACK"),
        (enabled("WITH_PIPEWIRE", true), use_pipewire, "PipeWire"),
        (
            enabled("WITH_WAYLAND", true),
            use_wayland,
            "Wayland/XDG Desktop Portal",
        ),
        (enabled("WITH_V4L2", true), use_v4l2, "V4L2/libv4l2"),
    ] {
        if requested && !available {
            println!("cargo:warning={name} development files not found; support disabled");
        }
    }
    let (gl_library, glu_library) =
        if enabled("WITH_GLINJECT", true) && enabled("WITH_OPENGL_RECORDING", true) {
            (probe("gl", false), probe("glu", false))
        } else {
            (None, None)
        };
    let use_glinject = gl_library.is_some() && glu_library.is_some();
    if enabled("WITH_GLINJECT", true) && enabled("WITH_OPENGL_RECORDING", true) && !use_glinject {
        println!(
            "cargo:warning=OpenGL/GLU development files not found; GLInject library will not be built"
        );
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let x86 = enabled(
        "ENABLE_X86_ASM",
        target_arch == "x86" || target_arch == "x86_64",
    );
    if x86 && target_arch != "x86" && target_arch != "x86_64" {
        panic!("ENABLE_X86_ASM is only supported for x86 and x86_64 targets");
    }
    let qt_major = if qt.starts_with("Qt6") { "6" } else { "5" };
    let qt_tools = qt_tool_dirs(qt_major, &qt_library_dirs);
    let moc = tool(
        "SSR_MOC",
        &[
            if qt_major == "6" {
                "moc-qt6"
            } else {
                "moc-qt5"
            },
            if qt_major == "6" { "moc6" } else { "moc5" },
            "moc",
        ],
        qt_major,
        &qt_tools,
    );
    let rcc = tool(
        "SSR_RCC",
        &[
            if qt_major == "6" {
                "rcc-qt6"
            } else {
                "rcc-qt5"
            },
            if qt_major == "6" { "rcc6" } else { "rcc5" },
            "rcc",
        ],
        qt_major,
        &qt_tools,
    );
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut generated = Vec::new();
    let mut moc_args = Vec::new();
    for dir in [
        "src",
        "src/AV",
        "src/AV/Input",
        "src/AV/Output",
        "src/common",
        "src/GUI",
    ] {
        moc_args.push(format!("-I{dir}"));
    }
    let mut package_definitions = Vec::new();
    for lib in &libraries {
        for path in &lib.include_paths {
            moc_args.push(format!("-I{}", path.display()));
        }
        for (name, value) in &lib.defines {
            let define = value
                .as_ref()
                .map_or_else(|| name.clone(), |value| format!("{name}={value}"));
            moc_args.push(format!("-D{define}"));
            package_definitions.push((name.clone(), value.clone()));
        }
    }
    for (name, value) in [
        ("SSR_USE_X86_ASM", x86),
        (
            "SSR_USE_FFMPEG_VERSIONS",
            enabled("ENABLE_FFMPEG_VERSIONS", true),
        ),
        (
            "SSR_USE_JACK_METADATA",
            enabled("ENABLE_JACK_METADATA", true) && use_jack,
        ),
        (
            "SSR_USE_OPENGL_RECORDING",
            enabled("WITH_OPENGL_RECORDING", true),
        ),
        ("SSR_USE_V4L2", use_v4l2),
        ("SSR_USE_PIPEWIRE", use_pipewire),
        ("SSR_USE_WAYLAND", use_wayland),
        ("SSR_USE_ALSA", use_alsa),
        ("SSR_USE_PULSEAUDIO", use_pulse),
        ("SSR_USE_JACK", use_jack),
    ] {
        moc_args.push(format!("-D{name}={}", if value { "1" } else { "0" }));
    }
    moc_args.push(format!(
        "-DSSR_SYSTEM_DIR=\"{}\"",
        env::var("SSR_SYSTEM_DIR").unwrap_or_else(|_| "/usr/share/simplescreenrecorder".into())
    ));
    moc_args.push(format!(
        "-DSSR_VERSION=\"{}\"",
        env::var("CARGO_PKG_VERSION").unwrap()
    ));

    // Cargo replaces CMake AUTOMOC: only headers containing Q_OBJECT need moc.
    let mut headers = Vec::new();
    fn collect_headers(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_headers(&p, out);
            } else if p.extension().is_some_and(|e| e == "hpp") {
                out.push(p);
            }
        }
    }
    collect_headers(Path::new("src"), &mut headers);
    for header in headers {
        let contents = fs::read_to_string(&header).unwrap_or_default();
        if contents.contains("Q_OBJECT") {
            let target = out.join(format!("moc_{}.cpp", generated.len()));
            let mut command = Command::new(&moc);
            run(
                command.args(&moc_args).arg("-o").arg(&target).arg(&header),
                "Qt moc",
            );
            generated.push(target);
        }
    }
    let qrc = out.join("qrc_resources.cpp");
    run(
        Command::new(&rcc)
            .arg("--name")
            .arg("resources")
            .arg("-o")
            .arg(&qrc)
            .arg("data/resources/resources.qrc"),
        "Qt resource compiler",
    );
    generated.push(qrc);

    let system_dir =
        env::var("SSR_SYSTEM_DIR").unwrap_or_else(|_| "/usr/share/simplescreenrecorder".into());
    let system_dir_define = format!("\"{system_dir}\"");
    let version_define = format!("\"{}\"", env::var("CARGO_PKG_VERSION").unwrap());
    let definitions = vec![
        (
            "SSR_USE_X86_ASM".to_owned(),
            if x86 { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_FFMPEG_VERSIONS".to_owned(),
            if enabled("ENABLE_FFMPEG_VERSIONS", true) {
                "1"
            } else {
                "0"
            }
            .to_owned(),
        ),
        (
            "SSR_USE_JACK_METADATA".to_owned(),
            if enabled("ENABLE_JACK_METADATA", true) && use_jack {
                "1"
            } else {
                "0"
            }
            .to_owned(),
        ),
        (
            "SSR_USE_OPENGL_RECORDING".to_owned(),
            if enabled("WITH_OPENGL_RECORDING", true) {
                "1"
            } else {
                "0"
            }
            .to_owned(),
        ),
        (
            "SSR_USE_V4L2".to_owned(),
            if use_v4l2 { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_PIPEWIRE".to_owned(),
            if use_pipewire { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_WAYLAND".to_owned(),
            if use_wayland { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_ALSA".to_owned(),
            if use_alsa { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_PULSEAUDIO".to_owned(),
            if use_pulse { "1" } else { "0" }.to_owned(),
        ),
        (
            "SSR_USE_JACK".to_owned(),
            if use_jack { "1" } else { "0" }.to_owned(),
        ),
        ("SSR_SYSTEM_DIR".to_owned(), system_dir_define),
        ("SSR_VERSION".to_owned(), version_define),
    ];
    let include_dirs: Vec<PathBuf> = [
        "src",
        "src/AV",
        "src/AV/Input",
        "src/AV/Output",
        "src/common",
        "src/GUI",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let package_include_dirs: Vec<PathBuf> = libraries
        .iter()
        .flat_map(|lib| lib.include_paths.iter().cloned())
        .collect();

    fn configure_cpp(
        build: &mut cc::Build,
        definitions: &[(String, String)],
        package_definitions: &[(String, Option<String>)],
        include_dirs: &[PathBuf],
        package_include_dirs: &[PathBuf],
    ) {
        build.cpp(true).std("c++17").warnings(false);
        for (name, value) in definitions {
            build.define(name.as_str(), Some(value.as_str()));
        }
        for (name, value) in package_definitions {
            build.define(name, value.as_deref());
        }
        for path in include_dirs.iter().chain(package_include_dirs.iter()) {
            build.include(path);
        }
    }

    let mut sources = Vec::new();
    collect_cpp(Path::new("src"), &mut sources);
    let mut sse2_sources = Vec::new();
    let mut ssse3_sources = Vec::new();
    sources.retain(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.contains("_SSE2.cpp") {
            if x86 {
                sse2_sources.push(path.clone());
            }
            false
        } else if name.contains("_SSSE3.cpp") {
            if x86 {
                ssse3_sources.push(path.clone());
            }
            false
        } else {
            true
        }
    });
    sources.extend(generated);

    let mut build = cc::Build::new();
    configure_cpp(
        &mut build,
        &definitions,
        &package_definitions,
        &include_dirs,
        &package_include_dirs,
    );
    for source in sources {
        build.file(source);
    }
    build.compile("ssr_cpp");

    if !sse2_sources.is_empty() {
        let mut simd = cc::Build::new();
        configure_cpp(
            &mut simd,
            &definitions,
            &package_definitions,
            &include_dirs,
            &package_include_dirs,
        );
        simd.flag("-msse2");
        for source in sse2_sources {
            simd.file(source);
        }
        simd.compile("ssr_sse2");
    }
    if !ssse3_sources.is_empty() {
        let mut simd = cc::Build::new();
        configure_cpp(
            &mut simd,
            &definitions,
            &package_definitions,
            &include_dirs,
            &package_include_dirs,
        );
        simd.flag("-mssse3");
        for source in ssse3_sources {
            simd.file(source);
        }
        simd.compile("ssr_ssse3");
    }

    // `probe()` uses `cargo_metadata(true)`, which already emits the library
    // search paths, libraries, and linker arguments for Cargo. In particular,
    // `Library::ld_args` contains grouped `-Wl` subarguments, not raw `-L`/`-l`
    // flags, so it must not be parsed as a flat list here.

    println!("cargo:rustc-link-lib=pthread");
    println!("cargo:rustc-link-lib=dl");
    println!("cargo:rustc-link-lib=rt");
    println!("cargo:rustc-link-lib=X11");
    println!("cargo:rustc-link-lib=Xext");
    println!("cargo:rustc-link-lib=Xfixes");
    println!("cargo:rustc-link-lib=Xi");
    println!("cargo:rustc-link-lib=Xinerama");

    let translations_dir = out.join("translations");
    fs::create_dir_all(&translations_dir).expect("create translations output directory");
    let lrelease = find_qt_tool(
        "SSR_LRELEASE",
        &[
            if qt_major == "6" {
                "lrelease-qt6"
            } else {
                "lrelease-qt5"
            },
            if qt_major == "6" {
                "lrelease6"
            } else {
                "lrelease5"
            },
            "lrelease",
        ],
        qt_major,
        &qt_tools,
    );
    if let Some(lrelease) = lrelease {
        for language in [
            "ar", "bg", "cs", "de", "el", "es", "fr", "gl", "he", "hu", "id", "it", "ja", "ko",
            "lt", "nl", "pl", "pt_BR", "ru", "sk", "sr", "sv", "uk", "zh_CN", "zh_TW",
        ] {
            let input = format!("src/translations/simplescreenrecorder_{language}.ts");
            let output = translations_dir.join(format!("simplescreenrecorder_{language}.qm"));
            run(
                Command::new(&lrelease)
                    .arg("-silent")
                    .arg(&input)
                    .arg("-qm")
                    .arg(&output),
                "Qt translation compiler",
            );
        }
    } else {
        println!(
            "cargo:warning=Qt Linguist lrelease not found; translation catalogs will not be generated"
        );
    }
    println!(
        "cargo:rustc-env=SSR_TRANSLATIONS_DIR={}",
        translations_dir.display()
    );

    // Build the preload library with the same Rust-controlled toolchain.
    if use_glinject {
        let gl = gl_library
            .as_ref()
            .expect("OpenGL development files are required for GLInject");
        let glu = glu_library
            .as_ref()
            .expect("GLU development files are required for GLInject");
        let xfixes =
            probe("xfixes", true).expect("XFixes development files are required for GLInject");
        let cxx = env::var("CXX").unwrap_or_else(|_| "c++".into());
        let library = out.join("libssr-glinject.so");
        let mut command = Command::new(cxx);
        command.args(["-shared", "-fPIC", "-std=c++17", "-O2", "-Iglinject"]);
        for path in gl
            .include_paths
            .iter()
            .chain(glu.include_paths.iter())
            .chain(xfixes.include_paths.iter())
        {
            command.arg(format!("-I{}", path.display()));
        }
        for source in [
            "GLInject.cpp",
            "GLXFrameGrabber.cpp",
            "Hook.cpp",
            "SSRVideoStreamWriter.cpp",
            "plthook_elf.cpp",
        ] {
            command.arg(Path::new("glinject").join(source));
        }
        command.arg("-o").arg(&library);
        for lib in gl
            .libs
            .iter()
            .chain(glu.libs.iter())
            .chain(xfixes.libs.iter())
        {
            command.arg(format!("-l{lib}"));
        }
        for path in gl
            .link_paths
            .iter()
            .chain(glu.link_paths.iter())
            .chain(xfixes.link_paths.iter())
        {
            command.arg("-L").arg(path);
        }
        command.args(["-ldl", "-lrt", "-pthread"]);
        run(&mut command, "GLInject shared-library compilation");
        println!("cargo:rustc-env=SSR_GLINJECT_LIBRARY={}", library.display());
    }
}
