use std::{env, fs, path::{Path, PathBuf}, process::Command};

fn enabled(name: &str, default: bool) -> bool {
    env::var(name).map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(default)
}
fn tool(name: &str, candidates: &[&str]) -> PathBuf {
    if let Ok(value) = env::var(name) { return value.into(); }
    for candidate in candidates {
        if Command::new(*candidate).arg("--version").output().is_ok() { return (*candidate).into(); }
    }
    panic!("Required Qt tool not found (set {name} or install one of: {})", candidates.join(", "));
}
fn run(command: &mut Command, description: &str) {
    let status = command.status().unwrap_or_else(|e| panic!("failed to run {description}: {e}"));
    if !status.success() { panic!("{description} failed with {status}"); }
}
fn collect_cpp(dir: &Path, output: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() { collect_cpp(&path, output); }
        else if path.extension().is_some_and(|ext| ext == "cpp") { output.push(path); }
    }
}
fn probe(name: &str, required: bool) -> Option<pkg_config::Library> {
    match pkg_config::Config::new().cargo_metadata(true).probe(name) {
        Ok(lib) => Some(lib),
        Err(error) if required => panic!("Missing required development dependency `{name}`: {error}"),
        Err(_) => None,
    }
}
fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=glinject");
    println!("cargo:rerun-if-changed=data/resources/resources.qrc");
    println!("cargo:rerun-if-changed=data/resources");
    println!("cargo:rerun-if-env-changed=SSR_SYSTEM_DIR");
    for key in ["WITH_ALSA", "WITH_PULSEAUDIO", "WITH_JACK", "WITH_PIPEWIRE",
                "WITH_V4L2", "WITH_OPENGL_RECORDING", "WITH_GLINJECT", "ENABLE_X86_ASM",
                "ENABLE_FFMPEG_VERSIONS", "ENABLE_JACK_METADATA"] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let qt = if pkg_config::Config::new().probe("Qt6Widgets").is_ok() {
        "Qt6Widgets"
    } else if pkg_config::Config::new().probe("Qt5Widgets").is_ok() {
        "Qt5Widgets"
    } else {
        panic!("Qt 6 or Qt 5 development files are required (Qt4 is no longer supported by this Rust build)");
    };
    let mut libraries = Vec::new();
    let mut found = std::collections::HashSet::new();
    for (name, required) in [
        ("libavformat", true), ("libavcodec", true), ("libavutil", true),
        ("libswscale", true), (qt, true), ("x11", true), ("xext", true),
        ("xfixes", true), ("xi", true), ("xinerama", true),
        ("alsa", enabled("WITH_ALSA", true)),
        ("libpulse", enabled("WITH_PULSEAUDIO", true)),
        ("jack", enabled("WITH_JACK", true)),
        ("libpipewire-0.3", enabled("WITH_PIPEWIRE", true)),
        ("libspa-0.2", enabled("WITH_PIPEWIRE", true)),
    ] {
        if let Some(lib) = probe(name, required) {
            found.insert(name.to_owned());
            libraries.push(lib);
        }
    }
    if qt == "Qt5Widgets" {
        if let Some(lib) = probe("Qt5X11Extras", true) { libraries.push(lib); }
    }
    let use_alsa = enabled("WITH_ALSA", true) && found.contains("alsa");
    let use_pulse = enabled("WITH_PULSEAUDIO", true) && found.contains("libpulse");
    let use_jack = enabled("WITH_JACK", true) && found.contains("jack");
    let use_pipewire = enabled("WITH_PIPEWIRE", true)
        && found.contains("libpipewire-0.3") && found.contains("libspa-0.2");
    for (requested, available, name) in [
        (enabled("WITH_ALSA", true), use_alsa, "ALSA"),
        (enabled("WITH_PULSEAUDIO", true), use_pulse, "PulseAudio"),
        (enabled("WITH_JACK", true), use_jack, "JACK"),
        (enabled("WITH_PIPEWIRE", true), use_pipewire, "PipeWire"),
    ] {
        if requested && !available { println!("cargo:warning={name} development files not found; support disabled"); }
    }
    let (gl_library, glu_library) = if enabled("WITH_GLINJECT", true) && enabled("WITH_OPENGL_RECORDING", true) {
        (probe("gl", false), probe("glu", false))
    } else { (None, None) };
    let use_glinject = gl_library.is_some() && glu_library.is_some();
    if enabled("WITH_GLINJECT", true) && enabled("WITH_OPENGL_RECORDING", true) && !use_glinject {
        println!("cargo:warning=OpenGL/GLU development files not found; GLInject library will not be built");
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let x86 = enabled("ENABLE_X86_ASM", target_arch == "x86" || target_arch == "x86_64");
    if x86 && target_arch != "x86" && target_arch != "x86_64" {
        panic!("ENABLE_X86_ASM is only supported for x86 and x86_64 targets");
    }
    let qt_prefix = if qt.starts_with("Qt6") { "Qt6" } else { "Qt5" };
    let moc = tool("SSR_MOC", &[if qt_prefix == "Qt6" { "moc-qt6" } else { "moc-qt5" }, "moc"]);
    let rcc = tool("SSR_RCC", &[if qt_prefix == "Qt6" { "rcc-qt6" } else { "rcc-qt5" }, "rcc"]);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut generated = Vec::new();
    let mut moc_args = Vec::new();
    for dir in ["src", "src/AV", "src/AV/Input", "src/AV/Output", "src/common", "src/GUI"] {
        moc_args.push(format!("-I{dir}"));
    }
    let mut package_definitions = Vec::new();
    for lib in &libraries {
        for path in &lib.include_paths { moc_args.push(format!("-I{}", path.display())); }
        for (name, value) in &lib.defines {
            let define = value.as_ref().map_or_else(|| name.clone(), |value| format!("{name}={value}"));
            moc_args.push(format!("-D{define}"));
            package_definitions.push((name.clone(), value.clone()));
        }
    }
    for (name, value) in [
        ("SSR_USE_X86_ASM", x86),
        ("SSR_USE_FFMPEG_VERSIONS", enabled("ENABLE_FFMPEG_VERSIONS", true)),
        ("SSR_USE_JACK_METADATA", enabled("ENABLE_JACK_METADATA", true) && use_jack),
        ("SSR_USE_OPENGL_RECORDING", enabled("WITH_OPENGL_RECORDING", true)),
        ("SSR_USE_V4L2", enabled("WITH_V4L2", true)),
        ("SSR_USE_PIPEWIRE", use_pipewire),
        ("SSR_USE_ALSA", use_alsa),
        ("SSR_USE_PULSEAUDIO", use_pulse),
        ("SSR_USE_JACK", use_jack),
    ] {
        moc_args.push(format!("-D{name}={}", if value { "1" } else { "0" }));
    }
    moc_args.push(format!("-DSSR_SYSTEM_DIR=\"{}\"", env::var("SSR_SYSTEM_DIR").unwrap_or_else(|_| "/usr/share/simplescreenrecorder".into())));
    moc_args.push(format!("-DSSR_VERSION=\"{}\"", env::var("CARGO_PKG_VERSION").unwrap()));

    // Cargo replaces CMake AUTOMOC: only headers containing Q_OBJECT need moc.
    let mut headers = Vec::new();
    fn collect_headers(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() { collect_headers(&p, out); }
            else if p.extension().is_some_and(|e| e == "h") { out.push(p); }
        }
    }
    collect_headers(Path::new("src"), &mut headers);
    for header in headers {
        let contents = fs::read_to_string(&header).unwrap_or_default();
        if contents.contains("Q_OBJECT") {
            let target = out.join(format!("moc_{}.cpp", generated.len()));
            let mut command = Command::new(&moc);
            run(command.args(&moc_args).arg("-o").arg(&target).arg(&header), "Qt moc");
            generated.push(target);
        }
    }
    let qrc = out.join("qrc_resources.cpp");
    run(Command::new(&rcc).arg("--name").arg("resources").arg("-o").arg(&qrc)
        .arg("data/resources/resources.qrc"), "Qt resource compiler");
    generated.push(qrc);

    let system_dir = env::var("SSR_SYSTEM_DIR").unwrap_or_else(|_| "/usr/share/simplescreenrecorder".into());
    let system_dir_define = format!("\"{system_dir}\"");
    let version_define = format!("\"{}\"", env::var("CARGO_PKG_VERSION").unwrap());
    let definitions = vec![
        ("SSR_USE_X86_ASM".to_owned(), if x86 { "1" } else { "0" }.to_owned()),
        ("SSR_USE_FFMPEG_VERSIONS".to_owned(), if enabled("ENABLE_FFMPEG_VERSIONS", true) { "1" } else { "0" }.to_owned()),
        ("SSR_USE_JACK_METADATA".to_owned(), if enabled("ENABLE_JACK_METADATA", true) { "1" } else { "0" }.to_owned()),
        ("SSR_USE_OPENGL_RECORDING".to_owned(), if enabled("WITH_OPENGL_RECORDING", true) { "1" } else { "0" }.to_owned()),
        ("SSR_USE_V4L2".to_owned(), if enabled("WITH_V4L2", true) { "1" } else { "0" }.to_owned()),
        ("SSR_USE_PIPEWIRE".to_owned(), if use_pipewire { "1" } else { "0" }.to_owned()),
        ("SSR_USE_ALSA".to_owned(), if use_alsa { "1" } else { "0" }.to_owned()),
        ("SSR_USE_PULSEAUDIO".to_owned(), if use_pulse { "1" } else { "0" }.to_owned()),
        ("SSR_USE_JACK".to_owned(), if use_jack { "1" } else { "0" }.to_owned()),
        ("SSR_SYSTEM_DIR".to_owned(), system_dir_define),
        ("SSR_VERSION".to_owned(), version_define),
    ];
    let include_dirs: Vec<PathBuf> = ["src", "src/AV", "src/AV/Input", "src/AV/Output", "src/common", "src/GUI"]
        .iter().map(PathBuf::from).collect();
    let package_include_dirs: Vec<PathBuf> = libraries.iter()
        .flat_map(|lib| lib.include_paths.iter().cloned()).collect();

    fn configure_cpp(build: &mut cc::Build, definitions: &[(String, String)],
                     package_definitions: &[(String, Option<String>)],
                     include_dirs: &[PathBuf], package_include_dirs: &[PathBuf]) {
        build.cpp(true).std("c++17").warnings(false);
        for (name, value) in definitions { build.define(name.as_str(), Some(value.as_str())); }
        for (name, value) in package_definitions { build.define(name, value.as_deref()); }
        for path in include_dirs.iter().chain(package_include_dirs.iter()) { build.include(path); }
    }

    let mut sources = Vec::new();
    collect_cpp(Path::new("src"), &mut sources);
    let mut sse2_sources = Vec::new();
    let mut ssse3_sources = Vec::new();
    sources.retain(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.contains("_SSE2.cpp") {
            if x86 { sse2_sources.push(path.clone()); }
            false
        } else if name.contains("_SSSE3.cpp") {
            if x86 { ssse3_sources.push(path.clone()); }
            false
        } else { true }
    });
    sources.extend(generated);

    let mut build = cc::Build::new();
    configure_cpp(&mut build, &definitions, &package_definitions, &include_dirs, &package_include_dirs);
    for source in sources { build.file(source); }
    build.compile("ssr_cpp");

    if !sse2_sources.is_empty() {
        let mut simd = cc::Build::new();
        configure_cpp(&mut simd, &definitions, &package_definitions, &include_dirs, &package_include_dirs);
        simd.flag("-msse2");
        for source in sse2_sources { simd.file(source); }
        simd.compile("ssr_sse2");
    }
    if !ssse3_sources.is_empty() {
        let mut simd = cc::Build::new();
        configure_cpp(&mut simd, &definitions, &package_definitions, &include_dirs, &package_include_dirs);
        simd.flag("-mssse3");
        for source in ssse3_sources { simd.file(source); }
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
    let lrelease = [if qt_prefix == "Qt6" { "lrelease-qt6" } else { "lrelease-qt5" }, "lrelease"]
        .into_iter().find(|candidate| Command::new(*candidate).arg("-version").output().is_ok());
    if let Some(lrelease) = lrelease {
        //let lrelease = *lrelease;
        for language in ["ar","bg","cs","de","el","es","fr","gl","he","hu","id","it","ja","ko","lt","nl","pl","pt_BR","ru","sk","sr","sv","uk","zh_CN","zh_TW"] {
            let input = format!("src/translations/simplescreenrecorder_{language}.ts");
            let output = translations_dir.join(format!("simplescreenrecorder_{language}.qm"));
            run(Command::new(lrelease).arg("-silent").arg(&input).arg("-qm").arg(&output), "Qt translation compiler");
        }
    }
    println!("cargo:rustc-env=SSR_TRANSLATIONS_DIR={}", translations_dir.display());

    // Build the preload library with the same Rust-controlled toolchain.
    if use_glinject {
        let gl = gl_library.as_ref().expect("OpenGL development files are required for GLInject");
        let glu = glu_library.as_ref().expect("GLU development files are required for GLInject");
        let xfixes = probe("xfixes", true).expect("XFixes development files are required for GLInject");
        let cxx = env::var("CXX").unwrap_or_else(|_| "c++".into());
        let library = out.join("libssr-glinject.so");
        let mut command = Command::new(cxx);
        command.args(["-shared", "-fPIC", "-std=c++17", "-O2", "-Iglinject"]);
        for path in gl.include_paths.iter().chain(glu.include_paths.iter()).chain(xfixes.include_paths.iter()) {
            command.arg(format!("-I{}", path.display()));
        }
        for source in ["GLInject.cpp", "GLXFrameGrabber.cpp", "Hook.cpp",
                       "SSRVideoStreamWriter.cpp", "plthook_elf.cpp"] {
            command.arg(Path::new("glinject").join(source));
        }
        command.arg("-o").arg(&library);
        for lib in gl.libs.iter().chain(glu.libs.iter()).chain(xfixes.libs.iter()) {
            command.arg(format!("-l{lib}"));
        }
        for path in gl.link_paths.iter().chain(glu.link_paths.iter()).chain(xfixes.link_paths.iter()) {
            command.arg("-L").arg(path);
        }
        command.args(["-ldl", "-lrt", "-pthread"]);
        run(&mut command, "GLInject shared-library compilation");
        println!("cargo:rustc-env=SSR_GLINJECT_LIBRARY={}", library.display());
    }
}
