# Rusty Media: Software Requirements Specification

| | |
|---|---|
| Version | 0.2 (draft, with v0.2.0 test findings) |
| Date | 2026-12-20 |
| Baseline | v0.2.0 |
| Status | Draft for review. Items marked **[OPEN]** need a decision before production work starts. |

## 1. Introduction

### 1.1 Purpose

This document states what Rusty Media must do for its first production release on Windows (v1.0) and for the Android release that follows. It is the reference for planning, implementation and acceptance testing. The companion [Design Document](DESIGN.md) describes how the requirements are met.

### 1.2 Scope

Rusty Media is a fast, open-source media player written in Rust. It plays local video and music files using libmpv, with a Slint user interface styled after caelestia-shell (Material 3 Expressive, dark scheme).

In scope:

- Windows 10/11 x64 desktop application (release 1.0).
- Android phone application distributed as an APK (release 2.0).
- Local file playback of video and audio, a music library, playlists and subtitles.

Out of scope:

- iOS, macOS and Linux as supported release targets (Linux is used for development and CI only).
- Streaming services, DRM-protected content, accounts or cloud sync.
- Media editing, conversion or recording.

### 1.3 Definitions

| Term | Meaning |
|---|---|
| libmpv | The mpv player as a library; does decoding, audio output and video rendering. |
| Slint | Rust-native declarative UI toolkit used for all screens. |
| caelestia theme | The colour, shape, type and motion tokens copied from caelestia-shell, kept in `ui/theme.slint`. |
| Library | The app's index of the user's music files and their tags. |
| Queue | The ordered list of items that will play next. |
| Playlist | A named, saved list of items the user created. |

### 1.4 References

- caelestia-shell: https://github.com/caelestia-dots/shell
- mpv manual (properties and commands): https://mpv.io/manual/stable/
- Slint documentation: https://slint.dev/docs
- Material 3 Expressive guidelines: https://m3.material.io

## 2. Overall description

### 2.1 Product perspective

Rusty Media is a standalone desktop and mobile application. It has no server component. It depends on libmpv (shipped next to the executable on Windows) and the system's OpenGL driver.

### 2.2 Current state (v0.2.0)

What v0.2.0 already does, and what the requirements below build on:

| Area | v0.2.0 behaviour |
|---|---|
| Open media | Open-file dialog (rfd), or a path passed on the command line. |
| Video | libmpv renders into an OpenGL texture shown by Slint; hardware decoding `auto-safe`. |
| Transport | Play/pause, seek bar, back/forward 10 s buttons, mute, volume slider. |
| Keyboard | Space play/pause, M mute, Left/Right seek 5 s. |
| UI | Start screen and a floating control panel, caelestia colours, M3 Expressive slider and icon buttons. |
| State sync | UI polls mpv every 250 ms for position, duration, pause, mute and title. |
| Build and release | CI on Linux and Windows (fmt, clippy, tests); tag push builds a Windows zip with `libmpv-2.dll`. |

Known gaps in v0.2.0 that production must close: no fullscreen, no auto-hide of controls, no music view (audio files show an empty video area), no subtitles UI, no playlists or queue, no settings, no installer or file associations, and the control panel is always visible over the video.

### 2.2.1 Findings from v0.2.0 testing (owner, 2026-12-20)

| # | Finding | Requirement |
|---|---|---|
| F-1 | Opening a new video while one is playing makes the app stop responding. | PB-13 |
| F-2 | No playlist to manage the videos that are playing. | PL-1, PL-3, PL-6 |
| F-3 | Back and forward buttons don't show how many seconds the video moved. | PB-14 |
| F-4 | Fullscreen still shows the title bar; there is no cinema mode. | PB-5, PB-16 |
| F-5 | No settings panel. | ST-1 |
| F-6 | No aspect ratio button. | PB-15 |
| F-7 | Volume doesn't change from the keyboard or the mouse wheel. | PB-4 |
| F-8 | The controls float above the video instead of joining the window edges the way caelestia-shell's panels do. | UI-1 |

### 2.3 Users

- **Listener**: plays a personal music collection, wants a library, playlists and gapless playback.
- **Viewer**: plays downloaded videos and series, wants subtitles, fullscreen and resume.

Both expect the app to open instantly and stay out of the way.

### 2.4 Operating environment

| Platform | Minimum |
|---|---|
| Windows | Windows 10 21H2 or later, x64, OpenGL 3.3 capable GPU or driver |
| Android | **[OPEN]** proposed Android 8.0 (API 26), arm64-v8a, OpenGL ES 3.0 |

### 2.5 Constraints

- Written in Rust (stable toolchain). UI in Slint. Playback through libmpv only.
- Open source; every bundled dependency must have a licence compatible with distribution. libmpv builds are GPL or LGPL depending on configuration; the project is licensed GPL-3.0-or-later (decided 2026-12-20), which allows the GPL libmpv build already shipped.
- Visual design follows the caelestia tokens in `ui/theme.slint`; new UI must use those tokens, not hard-coded values.
- CI must stay green (fmt, clippy with warnings as errors, tests) on Linux and Windows.

### 2.6 Assumptions

- Users play local files. Network URLs may work through mpv but are not tested or supported in v1.
- The Google Sans Flex font is optional; the system font is the fallback.

## 3. Functional requirements

Priority: **M** must have for the release, **S** should have, **C** could have.

### 3.1 Playback (Windows v1)

| ID | Requirement | Pri |
|---|---|---|
| PB-1 | Double-clicking a media file in File Explorer opens the app straight into playback of that file, like VLC. Files can also be opened from the in-app Open button, drag-and-drop onto the window, a command-line argument, or "Open with". | M |
| PB-17 | No start screen. Launched without a file, the app opens on the empty player with the control panel showing an Open button; launched with a file, it shows the playing video (or music view) as its first frame. | M |
| PB-2 | Play every format libmpv supports; at minimum MP4, MKV, WebM, AVI, MOV, MP3, FLAC, OGG/Opus, M4A/AAC, WAV. | M |
| PB-3 | Play, pause, stop, seek by drag or click, seek ±5 s (keys) and ±10 s (buttons). | M |
| PB-4 | Volume 0–100 % and mute, from the slider, Up/Down arrow keys (5 % steps) and the mouse wheel over the video; volume persists between runs. | M |
| PB-5 | True fullscreen with no title bar or window border, toggled by F, double-click on the video or a button; Esc leaves. | M |
| PB-6 | Controls auto-hide after 3 s without pointer movement while video plays, and reappear on movement or key press. The cursor hides with them. | M |
| PB-7 | Resume a video from its last position when it is reopened (videos longer than 5 minutes). | S |
| PB-8 | Playback speed 0.25×–4×. | S |
| PB-9 | Audio and video track selection for files with several tracks. | S |
| PB-10 | Gapless playback between consecutive music tracks. | S |
| PB-11 | Frame step and screenshot. | C |
| PB-12 | Clear error message when a file cannot be opened, instead of a silent failure. | M |
| PB-13 | Opening a file while another plays switches to it without the UI freezing; the window keeps responding while the file dialog is open and while the new file loads. | M |
| PB-14 | Every seek from buttons or keys shows a short overlay with the jump ("+10 s", "−5 s"); repeated presses add up ("+30 s") and the overlay fades after about 1 s. | M |
| PB-15 | Aspect ratio button cycling Auto, 16:9, 4:3, 21:9, Stretch and Crop to fill; the choice shows briefly as an overlay and resets for the next file. | M |
| PB-16 | Cinema mode: fullscreen with only the video visible, controls, overlays and cursor hidden until the pointer moves or a key is pressed. | M |

### 3.2 Subtitles (Windows v1)

| ID | Requirement | Pri |
|---|---|---|
| SB-1 | Load embedded subtitle tracks and external files (SRT, ASS/SSA, VTT) with the same base name automatically. | M |
| SB-2 | Pick or turn off the subtitle track from the control panel. | M |
| SB-3 | Load a subtitle file manually. | M |
| SB-4 | Subtitle delay adjustment in 100 ms steps. | S |
| SB-5 | Subtitle size setting. | S |

### 3.3 Music library (Windows v1)

| ID | Requirement | Pri |
|---|---|---|
| LB-1 | The user adds one or more folders; the app scans them for audio files and reads tags (title, artist, album, album artist, track number, duration, cover art). | M |
| LB-2 | Browse by Songs, Albums and Artists, sorted by name. | M |
| LB-3 | Search across title, artist and album as the user types. | M |
| LB-4 | Rescan on start-up and on demand; detect added, changed and removed files. | M |
| LB-5 | Library of 20,000 tracks stays responsive (see NF-3). | M |
| LB-6 | A music "now playing" view with cover art, title, artist and album replaces the empty video area for audio files. | M |
| LB-7 | Watch library folders for changes while the app runs. | C |

### 3.4 Queue and playlists (Windows v1)

| ID | Requirement | Pri |
|---|---|---|
| PL-1 | Playing a song, album or artist fills the queue with it; next and previous move through the queue. | M |
| PL-2 | Shuffle and repeat (off, all, one). | M |
| PL-3 | Add to queue, play next, remove from queue, reorder by drag. | M |
| PL-4 | Create, rename, delete playlists; add and remove tracks; reorder. | M |
| PL-5 | Import and export M3U/M3U8 playlists. | S |
| PL-6 | Videos can be queued as well as music, with a "now playing" list beside the player to see, reorder and remove what plays next. | M |

### 3.5 Windows integration (Windows v1)

| ID | Requirement | Pri |
|---|---|---|
| WN-1 | A setup file (`rusty-media-<version>-setup.exe`), like VLC's, installs the app into its own folder, `C:\Program Files\Rusty Media`, with all its files (executable, `libmpv-2.dll`, licence) kept together there. It asks for administrator rights once and installs for all users. | M |
| WN-1a | Setup does the system integration: Start menu shortcut, optional desktop shortcut, file associations (WN-2), an entry in Windows "Installed apps" with version and publisher, and an uninstaller. It shows the licence and lets the user change the install folder. | M |
| WN-1b | Running a newer setup upgrades in place and keeps settings, library and playlists. Uninstalling removes the program folder and shortcuts, and asks before deleting user data. | M |
| WN-1c | User data (settings, library database, cover cache, logs) lives in `%APPDATA%\Rusty Media`, never in the program folder. | M |
| WN-1d | A portable zip stays available for users who don't want to install. | C |
| WN-2 | The installer registers Rusty Media for the supported video and audio formats (checked by default, can be unticked) so a double-click opens them in the app (PB-1); the app also appears in "Open with". Windows 10/11 may still ask the user to confirm the default app the first time. | M |
| WN-3 | Media keys and the Windows media overlay (SMTC) show title and artwork and control playback. | M |
| WN-4 | Single instance: double-clicking another file while the app runs plays it in the running window instead of opening a second one. | M |
| WN-5 | Taskbar thumbnail buttons (previous, play/pause, next). | C |
| WN-6 | Signed executable and installer. **[OPEN]** needs a code-signing certificate. | C |

### 3.6 Settings

| ID | Requirement | Pri |
|---|---|---|
| ST-1 | Settings panel reachable from the player and the navigation rail: library folders, default volume, seek step sizes, resume on/off, subtitle language preference and size, hardware decoding on/off, default aspect ratio. | M |
| ST-2 | Settings persist in a per-user config file and survive upgrades. | M |
| ST-3 | Light scheme and dynamic accent colour following caelestia's scheme options. | C |

### 3.7 Layout and look

| ID | Requirement | Pri |
|---|---|---|
| UI-1 | Panels (player controls, queue, settings) attach to a window edge the way caelestia-shell's drawers attach to the screen edge: no gap or margin, rounded only on the side facing the content, with concave corners where they meet the edge. They slide out from that edge when shown. | M |

### 3.8 Android (release 2.0)

| ID | Requirement | Pri |
|---|---|---|
| AN-1 | All of 3.1–3.4 with touch controls: tap to show controls, double-tap left/right to seek 10 s, swipe for volume and brightness. | M |
| AN-2 | Library reads from the device's shared music storage with the required runtime permission. | M |
| AN-3 | Background audio with a media notification and lock-screen controls (MediaSession). | M |
| AN-4 | Handles orientation changes and picture-in-picture for video. | S |
| AN-5 | Opens files shared from other apps (intent filters). | S |
| AN-6 | Distributed as a signed APK on GitHub Releases. | M |

## 4. Non-functional requirements

| ID | Requirement | Target (Windows reference: 4-core CPU, SSD, integrated GPU) |
|---|---|---|
| NF-1 | Cold start to visible window | under 500 ms |
| NF-2 | Open a local file to first frame or first audio | under 300 ms |
| NF-3 | Library: first scan of 20,000 tracks | under 60 s; later start-up rescans under 5 s; search results under 100 ms |
| NF-4 | Memory while playing 1080p video | under 250 MB |
| NF-5 | CPU while playing 1080p H.264 with hardware decoding | under 10 % |
| NF-6 | UI frame rate during animations and seeking | 60 fps, no dropped video frames caused by the UI |
| NF-7 | Install size (installer) | under 60 MB |
| NF-8 | Crash safety | library and playlists are never corrupted by a crash or power loss |
| NF-9 | Accessibility | every control has an accessible role and label; full keyboard operation; text contrast at least 4.5:1 against its background |
| NF-10 | Privacy | no telemetry and no network access unless the user opens a network URL |
| NF-11 | Quality gates | CI green on Linux and Windows; unit tests for library, playlist and settings logic |

## 5. External interfaces

- **User interface**: described in the Design Document, section 5.
- **Files**: reads media and subtitle files; reads and writes M3U/M3U8; writes its own config and database in the per-user data folder.
- **Operating system**: Windows shell (file associations, Open with, SMTC, single-instance messaging); Android intents, MediaSession and storage access.
- **Libraries**: libmpv client and render API; Slint; a tag reader (Design Document, section 4).

## 6. Acceptance

A release is accepted when every **M** requirement for that release has a passing manual test case or automated test, every NF target is measured on the reference machine and recorded in the release notes, and no known crash or data-loss bug is open.

## 7. Open points

Scope confirmed by the owner on 2026-12-20: Windows 1.0 first, then Android 2.0, as in section 3.

1. Android minimum version and ABIs.
2. Code signing for Windows.
