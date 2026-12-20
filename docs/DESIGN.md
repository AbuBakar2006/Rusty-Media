# Rusty Media: Design Document

| | |
|---|---|
| Version | 0.1 (draft) |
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
        Screens["Screens: Start, Player, Library, Playlists, Settings"]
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
| One `AppWindow` with start screen and control panel | `AppWindow` hosts a navigation rail and swaps screens (section 5). Player panel becomes its own component. |
| Errors printed to stderr | Errors reach the UI as a snackbar (PB-12) and are logged to a file. |
| `image-fit: fill` on the video image | Unchanged: mpv already letterboxes inside the texture it renders at window size. |

## 4. Components

### 4.1 player

- Wraps `libmpv2::Mpv`. Init options as today (`vo=libmpv`, `keep-open=yes`, `hwdec=auto-safe`) plus `gapless-audio=weak` (PB-10), `sub-auto=fuzzy` (SB-1), `audio-display=no` (we draw our own cover view, LB-6), and `input-default-bindings=no`.
- Event thread: loops on `wait_event`, converts `PropertyChange`, `EndFile` and `FileLoaded` into a `PlayerEvent` enum, sends it to the UI thread.
- Queue advance: on `EndFile` with reason EOF, asks `queue` for the next item. Gapless needs mpv to know the next file early, so the queue mirrors the next item into mpv's internal playlist (`loadfile <next> append`) rather than loading on EOF.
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

### 5.2 Screens

```mermaid
flowchart LR
    Start --> Player
    Library --> Player
    Playlists --> Player
    Player -- back / Esc --> Library
    Settings
    Rail["Navigation rail: Library, Playlists, Settings"] --- Library & Playlists & Settings
```

- **Navigation rail** (Windows, left edge) with Library, Playlists, Settings and a now-playing button. Collapses to a bottom bar on Android.
- **Start screen**: unchanged for a first run with no library folders; offers "Open file" and "Add music folder".
- **Library**: tabs for Songs, Albums, Artists; album grid with cover thumbnails; search field at top. Lists use Slint `ListView` with virtualised models so 20,000 rows stay smooth.
- **Player (video)**: today's floating panel, plus subtitle and audio track menus, speed, fullscreen and queue buttons. Panel and cursor hide after 3 s idle (PB-6) with a default-effects fade.
- **Player (music)**: cover art large on the left, title, artist, album on the right, same transport panel below; background tinted from the surface container colours.
- **Queue sheet**: side sheet sliding in from the right, drag to reorder.
- **Playlists**: list of playlists; detail view reuses the Songs list.
- **Settings**: grouped list (Library, Playback, Subtitles, Appearance, About).
- **Snackbar**: bottom-centre, surface-container-highest, for errors and confirmations.

### 5.3 Input

| Action | Keyboard | Mouse | Touch (Android) |
|---|---|---|---|
| Play / pause | Space, K | Click video | Tap centre button |
| Seek ±5 s / ±10 s | ← → / J L | Seek bar | Double-tap left or right |
| Volume | ↑ ↓ | Wheel over video | Swipe right side |
| Mute | M | Volume icon | |
| Fullscreen | F, Esc to leave | Double-click | Rotate |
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
- Windows installer: Inno Setup **[PROPOSED]** script in `packaging/windows/`, per-user install to `%LOCALAPPDATA%\Programs\Rusty Media`, optional file associations, built in the release workflow next to the existing zip.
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
| libmpv licence (GPL build from shinchiro) constrains the project licence | Decide the licence before 1.0 (SRS open point 3). |
| Unsigned Windows binaries trigger SmartScreen warnings | Document it for 1.0; signing is a "could" item. |

## 10. Delivery plan

1. **Foundation**: split `main.rs` into modules, mpv property observers, error snackbar, settings file.
2. **Player polish**: fullscreen, auto-hide, subtitles, track menus, resume, speed.
3. **Library**: SQLite, scanner, Songs/Albums/Artists, search, music now-playing view.
4. **Queue and playlists**, gapless, M3U.
5. **Windows integration**: SMTC, single instance, installer, file associations. Release **1.0**.
6. **Android**: build pipeline spike, touch UI, MediaSession, storage. Release **2.0**.
