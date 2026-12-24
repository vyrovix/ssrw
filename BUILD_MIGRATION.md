# Rust build-system migration

## Target ownership

- Rust/Cargo: dependency discovery, feature configuration, Qt MOC/RCC/lrelease
  invocation, C++ compiler orchestration, command wrappers and installation.
- C++: the screen recorder, media pipeline, Qt GUI, and ELF PLT hook implementation.
- Translation catalogs (`.ts`), desktop metadata, icons, man pages and output
  profiles remain data files; they are not implementation languages.

## Build entry points

`cargo build --release` builds the application, the Rust `ssr-glinject`
launcher, and the Rust maintenance utility. `build.rs` compiles the existing
C++ sources into a native static library and exposes the C++ entry point to the
small Rust executable shim. Qt MOC and RCC replace CMake AUTOMOC/AUTORCC.
Qt Linguist's `lrelease` compiles the existing translation catalogs.

`ssr-maintenance` replaces the former Bash build/install maintenance scripts.
`x264-preset-translator` replaces the PHP generator and accepts optional
preset-input and output directories.

## Compatibility boundaries

The migration deliberately retains Qt, FFmpeg, X11, audio and video system
libraries as native dependencies. Cargo replaces the build system; it
does not replace those libraries. Qt 4 and the historical qmake IDE project
files are retired. Qt 5 and Qt 6 are supported by the new build path.

Optional backends are enabled only when their development packages are
available. OpenGL injection is built when OpenGL development files are
available and `WITH_GLINJECT` is enabled. The initial Cargo implementation
builds the native GLInject library for the host architecture; the historical
optional 32-bit companion build is not yet reproduced.
