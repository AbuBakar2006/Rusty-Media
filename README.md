# Rusty Media

A fast, open-source media player for Windows and Android, written in Rust.
Video and music playback powered by [libmpv](https://mpv.io), UI built with [Slint](https://slint.dev),
styled after [caelestia-shell](https://github.com/caelestia-dots/shell).

> Early development.

## Building

Needs Rust (stable) and libmpv.

- **Linux:** `sudo apt install libmpv-dev`, then `cargo run -- path/to/video.mp4`
- **Windows:** download `mpv-dev-x86_64-*.7z` from [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases), extract it, copy `libmpv.dll.a` to `mpv.lib`, set `MPV_LIB_DIR` to that folder and put `libmpv-2.dll` next to the exe (or on `PATH`).

Controls: Space plays/pauses, Left/Right arrows seek 5 seconds.
