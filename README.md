SimpleScreenRecorder
====================

**Warning: The site simplescreenrecorder.com is FAKE and in no way affiliated with this project. Do NOT download SimpleScreenRecorder from that website, as it may contain malware. The only official webpage of the SimpleScreenRecorder project is [maartenbaert.be/simplescreenrecorder](https://www.maartenbaert.be/simplescreenrecorder/). See [this issue](https://github.com/MaartenBaert/ssr/issues/1086) for details.**

SimpleScreenRecorder is a screen recorder for Linux. Despite the name, this program is actually quite complex. It's 'simple' in the sense that it's easier to use than ffmpeg/avconv or VLC :).

There is a separate repository for SimpleScreenRecorder packages:
https://github.com/MaartenBaert/ssr-packages

![Screenshot](data/screenshots/screenshot01.png)

License
-------

GNU GPL v3 - read 'COPYING' for more info.

Compiling
---------

The project uses Cargo as its build orchestrator. The application and GLInject
implementation remain C++; Rust owns dependency discovery, Qt code/resource
generation, compilation orchestration, and installation utilities.

Install Rust (stable), a C++17 compiler, pkg-config, Qt 5 or Qt 6 development
tools, FFmpeg development libraries, and the development packages for the
optional audio backends you want to enable.

Build all targets:

    cargo build --release

Run the application from the repository:

    cargo run --release --bin simplescreenrecorder

The build script detects optional ALSA, PulseAudio, JACK and PipeWire
development packages. A missing optional package disables that backend and
prints a Cargo warning. FFmpeg, Qt, and the X11 development libraries are
required. Qt 4 is no longer supported by the Cargo build.

The following environment variables can override feature detection:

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

The Rust `ssr-glinject` executable replaces the former shell wrapper. It
supports the same command-line options and launches the requested program
with `libssr-glinject.so` added to `LD_PRELOAD`.

The build generates Qt `.qm` translation catalogs when `lrelease` is
available. The original `.ts` translation sources remain unchanged.

Update translation sources with Qt Linguist:

    cargo run --release --bin ssr-translations -- update

Remove obsolete translation entries while updating:

    cargo run --release --bin ssr-translations -- clean

The Rust `x264-preset-translator` binary replaces the former PHP generator.
Pass the directory containing `libx264-*.ffpreset` files and the output
directory as arguments.

Native dependencies
------------------

Required development dependencies:

- Rust stable (edition 2024) and Cargo
- GCC or Clang with C++17 support
- pkg-config
- Qt 5 (5.7+) or Qt 6, including `moc`, `rcc`, and optionally `lrelease`
- FFmpeg or Libav development libraries (`libavformat`, `libavcodec`,
  `libavutil`, `libswscale`)
- X11, Xext, Xfixes, Xi and Xinerama development libraries

Optional development dependencies enable ALSA, PulseAudio, JACK, PipeWire and
OpenGL injection. V4L2 support uses the Linux kernel video-device headers.
OpenGL injection is built for the host architecture; the historical optional
32-bit GLInject companion is not part of the initial Cargo migration.

For systems using Libav rather than FFmpeg, set
`ENABLE_FFMPEG_VERSIONS=0` when building. The default is `1` for FFmpeg.
