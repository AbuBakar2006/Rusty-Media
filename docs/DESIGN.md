# Rusty Media: Design Document

| | |
|---|---|
| Version | 0.2 (draft, with v0.2.0 test findings) |
| Date | 2026-12-20 |
| Baseline | v0.2.0 |
| Requirements | [SRS](SRS.md) (IDs such as PB-1 refer to it) |
| Status | Draft for review. Choices marked **[PROPOSED]** are recommendations not yet agreed. |

## 1. Goals

1. Start and open files faster than any other player the user has (NF-1, NF-2).
2. Keep one Rust codebase for Windows and Android, with platform code isolated behind small modules.
3. Let libmpv do everything media-related; the app only manages UI, library and state.
4. Look and move like caelestia-shell everywhere, through shared tokens.

## 2. Architecture

```mermaid
flowchart TB
    subgraph UI["Slint UI (ui/*.slint)"]
        Screens["Screens: Player, Library, Playlists, Settings"]
        Controls["controls.slint + theme.slint tokens"]
    end
    subgraph Core["Rust core (src/)"]
        App["app: state + command dispatch"]
        Player["player: mpv wrapper + events"]
        Video["video: GL render bridge"]
        Library["library: scanner + index"]
        Queue["queue + playlists"]
        Settings["settings"]
    end
    subgraph Platform["platform/ (cfg-gated)"]
        Win["windows: SMTC, single instance, file assoc"]
        And["android: MediaSession, storage, intents"]
    end
    mpv[(libmpv)]
    db[(SQLite library.db)]
    cfg[(settings.toml)]

    Screens -- callbacks --> App
    App -- properties / models --> Screens
    App --> Player --> mpv
    Video --> mpv
    App --> Library --> db
    App --> Queue --> db
    App --> Settings --> cfg
    App --> Platform
```

The UI never talks to libmpv directly. Slint callbacks go to `app`, which turns them into commands for `player`, `queue` or `library`. State flows back as Slint properties and `ModelRc` models. Everything that touches Slint runs on the UI thread; scanning and tag reading run on a worker thread and post results back with `slint::invoke_from_event_loop`.

## 3. What v0.2.0 has and what changes

v0.2.0 is two files of Rust (`main.rs`, `video.rs`) and three Slint files. The render bridge in `video.rs` works and stays as is. The rest of `main.rs` is split into modules as features arrive:

| v0.2.0 | Production |
|---|---|
| `Mpv` leaked as `&'static` in `main` | Same ownership model, wrapped in `player::Player` that exposes typed methods (`load`, `seek`, `set_volume`, `tracks`, ...). |
| 250 ms timer polling five properties | mpv property observers (`observe_property` on `time-pos`, `duration`, `pause`, `mute`, `volume`, `track-list`, `media-title`, `eof-reached`) drained by an event thread, forwarded to the UI thread. Removes the `shortcut:` comment in `main.rs`. |
| One `AppWindow` with start screen and control panel (start screen is dropped, SRS PB-17) | `AppWindow` hosts a navigation rail and swaps screens (section 5). Player panel becomes its own component. |
| `loadfile` and the 250 ms property reads called synchronously on the UI thread | All mpv commands go through a player thread or `command_async`; the UI thread only calls `mpv_render_*`. This is the fix for the freeze in section 3.1. |
| Errors printed to stderr | Errors reach the UI as a snackbar (PB-12) and are logged to a file. |
| `image-fit: fill` on the video image | Unchanged: mpv already letterboxes inside the texture it renders at window size. |

### 3.1 Why opening a second file freezes the app (finding F-1)

Likely cause, to be confirmed with a reproduction before the fix lands: Slint draws on the UI thread, so the UI thread is also libmpv's render thread. v0.2.0 calls `mpv.command("loadfile", ..., "replace")` synchronously from that same thread in the `open_file` callback. Replacing a playing file makes mpv tear down and re-create its video output, and the core waits for the render thread to finish a frame while doing so. The render thread is blocked inside `mpv_command`, waiting for the core, so neither side moves. The mpv render API docs warn against making synchronous mpv calls from the render thread for this reason. The 250 ms timer's `get_property` calls on the UI thread carry the same risk. The `rfd` dialog also blocks the UI thread while it is open.

Fix:

1. The UI thread never makes synchronous mpv client calls. Commands go over a channel to a player thread (or use `mpv_command_async`), and state comes back through property observers (section 4.1).
2. Use `rfd::AsyncFileDialog`, so the window keeps repainting while the dialog is open.
3. Add a regression check to the manual test list: open five files in a row while each is playing.

## 4. Components

### 4.1 player

- Wraps `libmpv2::Mpv`. Init options as today (`vo=libmpv`, `keep-open=yes`, `hwdec=auto-safe`) plus `gapless-audio=weak` (PB-10), `sub-auto=fuzzy` (SB-1), `audio-display=no` (we draw our own cover view, LB-6), and `input-default-bindings=no`.
- Event thread: loops on `wait_event`, converts `PropertyChange`, `EndFile` and `FileLoaded` into a `PlayerEvent` enum, sends it to the UI thread.
- Queue advance: on `EndFile` with reason EOF, asks `queue` for the next item. Gapless needs mpv to know the next file early, so the queue mirrors the next item into mpv's internal playlist (`loadfile <next> append`) rather than loading on EOF.
- Aspect ratio (PB-15): `video-aspect-override` set to `-1` (auto), `16:9`, `4:3` or `2.33`; Stretch sets `keepaspect=no`; Crop to fill sets `panscan=1.0`. Reset on `FileLoaded`.
- Volume (PB-4): `add volume ±5` from Up/Down keys and from a `scroll-event` handler on the video area.
- Resume (PB-7): on close or file change, store `(path hash, position)` in the database when duration is over 5 minutes and position is between 5 % and 95 %.

### 4.2 video

Unchanged from v0.2.0: libmpv renders through its OpenGL render API into a texture owned by `VideoRenderer`, which Slint shows as a `BorrowedOpenGLTexture`. On Android the same code runs against OpenGL ES 3.0 through Slint's GLES backend **[PROPOSED]**; if that path fails, fall back to `vo=gpu` on an Android `SurfaceView` behind the Slint window.

### 4.3 library

- Storage: SQLite through `rusqlite` with the bundled feature **[PROPOSED]**, WAL mode, in the per-user data folder. Gives crash safety (NF-8) and fast search (NF-3) with no server.
- Tags: `lofty` crate **[PROPOSED]** (pure Rust, reads ID3, Vorbis comments, MP4 and FLAC tags and embedded pictures).
- Scan: `walkdir` over each library folder on a worker thread. A file is re-read only when its size or mtime changed. Batches of 500 rows per transaction.
- Cover art: extracted once, resized to 512 px and 96 px thumbnails, cached as files keyed by album id.
- Search: an FTS5 table over title, artist and album, queried on each keystroke with a 100 ms debounce.

Schema sketch:

```sql
tracks(id, path UNIQUE, mtime, size, title, artist, album_id, track_no, disc_no, duration_ms)
albums(id, title, album_artist, year, cover_path)
artists(id, name UNIQUE)
playlists(id, name, created_at)
playlist_items(playlist_id, position, track_id NULL, path)   -- path keeps videos and missing files
resume(path_hash PRIMARY KEY, position_ms, updated_at)
folders(id, path UNIQUE)
tracks_fts USING fts5(title, artist, album, content='tracks')
```

### 4.4 queue and playlists

- `Queue` is an in-memory `Vec<Item>` plus current index, shuffle order and repeat mode. Saved to the database on change so the queue survives restarts.
- Playlists are rows in `playlists` / `playlist_items`. M3U import resolves relative paths against the playlist's folder; export writes UTF-8 M3U8 with `#EXTINF` lines (PL-5).

### 4.5 settings

`settings.toml` in the per-user config folder (`directories` crate), read with `serde` + `toml`. Unknown keys are kept, missing keys take defaults, so upgrades never break it (ST-2). Writes go to a temp file then rename.

### 4.6 platform

| Feature | Windows | Android |
|---|---|---|
| Media controls (WN-3, AN-3) | `souvlaki` crate **[PROPOSED]**, which wraps SMTC | MediaSession through JNI in a small Kotlin shim |
| Single instance (WN-4) | Named mutex + named pipe carrying the file path | Activity `launchMode=singleTask` |
| File associations (WN-2) | Written by the installer | Intent filters in the manifest (AN-5) |
| Storage | Plain file paths | MediaStore query for audio; Storage Access Framework for opened files |
| Packaging | Installer + portable zip (section 7) | `cargo-apk` or `xbuild` **[PROPOSED]**, libmpv from the mpv-android build scripts |

## 5. User interface

### 5.1 Visual language

All colours, radii, spacing, type sizes, durations and easing curves come from `ui/theme.slint` (caelestia defaults, dark scheme). Reusable controls live in `ui/controls.slint` (`IconButton`, `M3Slider`). New controls follow the same rules: round shapes that square slightly when pressed, state layers at 8 % hover and 12 % pressed, fast-spatial curve for size and shape, default-effects curve for colour.

Current v0.2.0 screens, for reference:

| Start screen | Playing |
|---|---|
| ![Start screen](images/start-screen.png) | ![Playing](images/playing.png) |

### 5.2 Edge-docked panels (UI-1)

v0.2.0 floats the control panel 16 px above the bottom edge with a shadow (see "Playing" above). caelestia-shell instead attaches its drawers to the screen border: the panel touches the edge, only the corners facing the content are rounded (`Tokens.extra-large`), and where the panel meets the edge the corner curves outward (a concave "inverted" corner) so panel and border read as one shape. The production player does the same:

- Player controls: full width, docked to the bottom edge, rounded top corners and concave corners at both ends. Hiding slides it down into the edge.
- Queue and settings: docked to the right edge, rounded on the left, concave corners at top and bottom.
- Concave corners are drawn as small `Path` elements filled with the panel colour, so they stay in sync with the panel's opacity and animation.
- No drop shadow; the panel separates from the video by colour (`surface-container` at 92 %).

### 5.3 Screens

```mermaid
flowchart LR
    Explorer["Double-click in Explorer"] --> Player
    Library --> Player
    Playlists --> Player
    Player -- back / Esc --> Library
    Settings
    Rail["Navigation rail: Library, Playlists, Settings"] --- Library & Playlists & Settings
```

- **Navigation rail** (Windows, left edge) with Library, Playlists, Settings and a now-playing button. Collapses to a bottom bar on Android.
- **No start screen (PB-17)**: the app always opens on the player. With a file argument (double-click, Open with, command line) the file is loaded the moment the video output is ready (as v0.2.0 already does for command-line files), so the first frame is the media. Without one, the player shows the dark background with the docked control panel and its Open button; the library is one click away on the rail.
- **Library**: tabs for Songs, Albums, Artists; album grid with cover thumbnails; search field at top. Lists use Slint `ListView` with virtualised models so 20,000 rows stay smooth.
- **Player (video)**: the control panel, plus subtitle and audio track menus, speed, aspect ratio, fullscreen, cinema mode, queue and settings buttons. Panel and cursor hide after 3 s idle (PB-6) by sliding down into the window edge.
- **Seek overlay (PB-14)**: a pill in the centre third of the video, on the side of the jump ("+10 s" on the right, "−10 s" on the left), surface-container-high at 90 % opacity. Repeated presses within 1 s add to the shown total; it fades with the default-effects curve. The same pill shows volume and aspect ratio changes.
- **Fullscreen and cinema mode (PB-5, PB-16)**: fullscreen uses Slint's `Window::set_fullscreen(true)`, which removes the title bar and border (v0.2.0 has no fullscreen, so maximising the window still showed the title bar). Cinema mode is fullscreen plus a flag that keeps the panel, overlays and cursor hidden until the pointer moves or a key is pressed.
- **Player (music)**: cover art large on the left, title, artist, album on the right, same transport panel below; background tinted from the surface container colours.
- **Queue sheet**: side sheet sliding in from the right, drag to reorder.
- **Playlists**: list of playlists; detail view reuses the Songs list.
- **Settings**: grouped list (Library, Playback, Subtitles, Appearance, About).
- **Snackbar**: bottom-centre, surface-container-highest, for errors and confirmations.

### 5.4 Input

| Action | Keyboard | Mouse | Touch (Android) |
|---|---|---|---|
| Play / pause | Space, K | Click video | Tap centre button |
| Seek ±5 s / ±10 s | ← → / J L | Seek bar | Double-tap left or right |
| Volume | ↑ ↓ (5 %) | Wheel over video | Swipe right side |
| Mute | M | Volume icon | |
| Fullscreen | F, Esc to leave | Double-click | Rotate |
| Cinema mode | T | Button in panel | |
| Aspect ratio | A | Button in panel | Button |
| Settings | Ctrl+, | Button / rail | Bottom bar |
| Next / previous | N / P, media keys | Buttons | Buttons, notification |
| Subtitles cycle | C | Track menu | Track menu |

## 6. Threads and data flow

| Thread | Owns | Talks to UI via |
|---|---|---|
| UI (Slint event loop) | All Slint objects, `app` state, render context | n/a |
| mpv render (mpv internal) | Frame decode | `request_redraw` through `invoke_from_event_loop` (as v0.2.0) |
| mpv events | `wait_event` loop | `invoke_from_event_loop` with `PlayerEvent` |
| Library worker | Scanning, tag reading, cover resizing, its own DB connection | `invoke_from_event_loop` with batches of rows |

The UI thread has its own read connection to SQLite; WAL mode lets the worker write while the UI reads.

## 7. Build, packaging and release

- CI (existing): fmt, clippy `-D warnings`, tests on Ubuntu and Windows; Windows release build artifact.
- Windows setup (WN-1 to WN-1d): Inno Setup **[PROPOSED]**, which produces a single `rusty-media-<version>-setup.exe`, script in `packaging/windows/rusty-media.iss`. CI installs it with `choco install innosetup` and runs `iscc` in `release.yml`, so each tagged release attaches the setup file next to the zip.
  - Installs for all users to `{autopf}\Rusty Media` (`C:\Program Files\Rusty Media`), `PrivilegesRequired=admin`, folder can be changed on the wizard page.
  - Program folder: `rusty-media.exe`, `libmpv-2.dll`, `LICENSE`, `README.md`, `unins000.exe`. Nothing the app writes goes here.
  - Wizard: licence page, folder page, tasks page with "Create a desktop shortcut" (unticked) and "Associate media files" (ticked).
  - File associations: a `RustyMedia.<ext>` ProgID per extension under `HKLM\Software\Classes` with `"<app>\rusty-media.exe" "%1"`, added to `OpenWithProgids` and the app's `Capabilities\FileAssociations` so it shows in Default Apps. Removed on uninstall.
  - Stable `AppId` GUID so a newer setup upgrades in place; setup closes the running app first.
  - Uninstall asks before deleting `%APPDATA%\Rusty Media`.
- Android: new CI job building an arm64 APK, signed with a key held in GitHub secrets.
- Versioning: SemVer; tag `vX.Y.Z` must match `Cargo.toml` (already enforced by `release.yml`).

## 8. Testing

- Unit tests: library diffing, tag-to-row mapping, queue (shuffle, repeat, reorder), M3U parse and write, settings defaults and upgrade, `format_time`.
- Integration tests: scan a fixture folder of tiny generated audio files into a temp database.
- Manual test checklist per release, one line per **M** requirement in the SRS.
- Performance: a small `--bench-startup` flag that prints time to first frame, measured on the reference machine before each release (NF-1, NF-2).

## 9. Risks

| Risk | Mitigation |
|---|---|
| libmpv OpenGL render API on Android GLES behaves differently | Spike it first in the Android phase; fallback in 4.2. |
| Slint `ListView` performance with very large models | Virtualised models with fixed row height; paging from SQLite if needed. |
| Bundled libraries must stay compatible with the project's GPL-3.0-or-later licence | Check each new dependency's licence in review. |
| Unsigned Windows binaries trigger SmartScreen warnings | Document it for 1.0; signing is a "could" item. |

## 10. Delivery plan

1. **Foundation**: fix the open-file freeze (section 3.1), split `main.rs` into modules, mpv property observers, error snackbar, settings file and settings panel.
2. **Player polish**: edge-docked panels, fullscreen and cinema mode, auto-hide, seek overlay, aspect ratio, keyboard and wheel volume, video queue panel, subtitles, track menus, resume, speed.
3. **Library**: SQLite, scanner, Songs/Albums/Artists, search, music now-playing view.
4. **Queue and playlists**, gapless, M3U.
5. **Windows integration**: SMTC, single instance, installer, file associations. Release **1.0**.
6. **Android**: build pipeline spike, touch UI, MediaSession, storage. Release **2.0**.
