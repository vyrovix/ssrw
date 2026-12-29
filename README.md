SimpleScreenRecorderWayland
====================
**Warning: The site simplescreenrecorder.com is FAKE and in no way affiliated with this project (SSRW) or the origin repository (SSR). Do NOT download SimpleScreenRecorder from that website, as it may contain malware.**

SSRW (SimpleScreenRecorderWayland) is a fork of SSR (SimpleScreenRecorder). SSRW aims to modernize the project with a Rust build system, modern UI with GPUI, and support for Wayland.

| Goal | Completion | Information | Status |
|------|------------|--------|-------------|
| Rust Build System | Mostly Complete | Migrate the project from a CMake-build system to a Rust build system. | The original CMake-based build system is replaced with a Rust-based build system. The main build option for SSRW has been completed; additional build options may be added later. |
| UI with GPUI | Partial Completion | Replace the QT-based GUI with GPUI to provide a modern and responsive UI that synergizes with the build system, which is already written in Rust. | The original QT-based GUI is still being replaced; the 'About' page is the only thing fully transitioned, and it doesn't yet match the originals style. The new GPUI interface is under development, with the final goal of moving the entire graphical interface to GPUI. |
| Wayland Support | Mostly Complete | Add Wayland support along with maintaining the already existing X11 support to enable screen recording on the majority of modern Linux desktop environments. | Wayland support has been added alongside the existing X11 support. There may be issues with both as they receive less testing each. X11 isn't as actively tested as Wayland; report any issues with X11 as SSRW tries to maintain both. |

Like SSR, SSRW aims to maintain complex and useful options in a 'simple' to-use UI.
- Simple, as in easier to use than ffmpeg/avconv or VLC.
- :3

License
-------
GNU GPL v3 - read 'COPYING' for more info.

Compiling
---------
The project uses Cargo as its build orchestrator. The application and GLInject implementation remains C++; Rust owns dependency discovery, Qt code/resource generation, compilation orchestration, and installation utilities.

Install Rust (stable), a C++17 compiler, pkg-config, Qt 5/6 development tools, FFmpeg development libraries, and the development packages for the optional audio backends you want to enable.

Build all targets:

    cargo build --release

Run the application from the repository:

    cargo run --release

The build script auto-detects optional ALSA, PulseAudio, JACK, PipeWire and V4L2 development packages. V4L2 requires `libv4l2` (the `libv4l2` pkg-config module and `libv4l2.h`), not only the Linux kernel video-device headers. A missing optional package disables that backend and prints a Cargo warning. Set a backend override to `1` to require its development package, or `0` to disable it. FFmpeg, Qt, and the X11 development libraries are always required. Qt 4 is no longer supported by the Cargo build.

The following environment variables can override optional-backend detection (`1` requires the backend and its development package; `0` disables it):

- `WITH_ALSA=0`
- `WITH_PULSEAUDIO=0`
- `WITH_JACK=0`
- `WITH_PIPEWIRE=0`
- `WITH_V4L2=0`
- `WITH_OPENGL_RECORDING=0`
- `WITH_GLINJECT=0`
- `ENABLE_X86_ASM=1`
- `ENABLE_FFMPEG_VERSIONS=0` (for Libav instead of FFmpeg)
- `ENABLE_JACK_METADATA=0`

Install the compiled application and its data files:

    sudo target/release/ssr-maintenance install

Uninstall files recorded by the installer:

    sudo target/release/ssr-maintenance uninstall

Refresh the system linker and desktop/icon caches:

    sudo target/release/ssr-maintenance postinstall

The Rust `ssr-glinject` executable replaces the former shell wrapper. It supports the same command-line options and launches the requested program with `libssr-glinject.so` added to `LD_PRELOAD`.

The build locates Qt host tools (`moc`, `rcc`, and optionally `lrelease`) using Qt's `QT_HOST_LIBEXECS`/`QT_HOST_BINS` query values, the Qt library directory, and common distribution paths. This includes Qt 6 installations that keep build tools under paths such as `/usr/lib64/qt6/libexec`. Tool versions are checked against the Qt Widgets version selected by pkg-config so a Qt 5 tool is not accidentally used with Qt 6 (or vice versa).

For custom Qt installations, set `SSR_QT_TOOLS_DIR` to the directory containing the Qt tools, or set individual executable paths with `SSR_MOC`, `SSR_RCC`, and `SSR_LRELEASE`. `lrelease` remains optional; without it, the application builds but translated `.qm` catalogs are not generated. The original `.ts` translation sources remain unchanged.

Update translation sources with Qt Linguist:

    cargo run --release --bin ssr-translations -- update

Remove obsolete translation entries while updating:

    cargo run --release --bin ssr-translations -- clean

The Rust `x264-preset-translator` binary replaces the former PHP generator.
Pass the directory containing `libx264-*.ffpreset` files and the output directory as arguments.

Native dependencies
-------------------
Required development dependencies:

- Rust stable (edition 2024) and Cargo
- GCC or Clang with C++17 support
- pkg-config
- Qt 5 (5.7+) or Qt 6, including `moc`, `rcc`, and optionally `lrelease`
- FFmpeg or Libav development libraries (`libavformat`, `libavcodec`,
  `libavutil`, `libswscale`)
- X11, Xext, Xfixes, Xi and Xinerama development libraries

Optional development dependencies enable ALSA, PulseAudio, JACK, PipeWire, V4L2 (`libv4l2`), and OpenGL injection. V4L2 also requires the Linux kernel video-device headers. OpenGL injection is built for the host architecture; the historical optional 32-bit GLInject companion is not part of the initial Cargo migration.

For systems using Libav rather than FFmpeg, set `ENABLE_FFMPEG_VERSIONS=0` when building. The default is `1` for FFmpeg.
