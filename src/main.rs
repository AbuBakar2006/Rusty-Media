#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod video;

use libmpv2::Mpv;
use slint::{GraphicsAPI, RenderingState, Timer, TimerMode};
use std::time::Duration;
use video::VideoRenderer;

slint::include_modules!();

/// Formats a position in seconds as `m:ss`, or `h:mm:ss` past an hour.
pub fn format_time(total_secs: u64) -> String {
    let (h, m, s) = (total_secs / 3600, total_secs / 60 % 60, total_secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn load(mpv: &Mpv, path: &str) {
    if let Err(e) = mpv.command("loadfile", &[path, "replace"]) {
        eprintln!("could not open {path}: {e}");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = AppWindow::new()?;

    // Lives for the whole program; the render context borrows it.
    let mpv: &'static Mpv = Box::leak(Box::new(Mpv::with_initializer(|init| {
        init.set_property("vo", "libmpv")?;
        init.set_property("keep-open", "yes")?;
        init.set_property("hwdec", "auto-safe")?;
        Ok(())
    })?));

    let mut renderer: Option<VideoRenderer> = None;
    // mpv drops video for files loaded before the render context exists.
    let mut startup_file = std::env::args().nth(1);
    let weak = app.as_weak();
    app.window()
        .set_rendering_notifier(move |state, api| match (state, api) {
            (RenderingState::RenderingSetup, GraphicsAPI::NativeOpenGL { get_proc_address }) => {
                let w = weak.clone();
                let redraw = move || {
                    let w = w.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = w.upgrade() {
                            app.window().request_redraw();
                        }
                    });
                };
                match VideoRenderer::new(mpv, *get_proc_address, redraw) {
                    Ok(r) => {
                        renderer = Some(r);
                        if let Some(path) = startup_file.take() {
                            load(mpv, &path);
                        }
                    }
                    Err(e) => eprintln!("video output unavailable: {e}"),
                }
            }
            (RenderingState::BeforeRendering, _) => {
                if let (Some(r), Some(app)) = (renderer.as_mut(), weak.upgrade()) {
                    let size = app.window().size();
                    if let Some(image) = r.render(size.width, size.height) {
                        app.set_frame(image);
                    }
                }
            }
            (RenderingState::RenderingTeardown, _) => renderer = None,
            _ => {}
        })?;

    app.on_open_file(move || {
        if let Some(path) = rfd::FileDialog::new().pick_file() {
            load(mpv, &path.to_string_lossy());
        }
    });
    app.on_toggle_pause(move || {
        let _ = mpv.command("cycle", &["pause"]);
    });
    app.on_toggle_mute(move || {
        let _ = mpv.command("cycle", &["mute"]);
    });
    app.on_seek(move |secs| {
        let _ = mpv.command("seek", &[&secs.to_string(), "absolute"]);
    });
    app.on_volume_changed(move |v| {
        let _ = mpv.set_property("volume", v as f64);
    });

    // shortcut: polls playback state 4x a second, switch to mpv property observers if it lags.
    let weak = app.as_weak();
    let poll = Timer::default();
    poll.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        let Some(app) = weak.upgrade() else { return };
        let pos = mpv.get_property::<f64>("time-pos").unwrap_or(0.0).max(0.0);
        let dur = mpv.get_property::<f64>("duration").unwrap_or(0.0).max(0.0);
        app.set_position(pos as f32);
        app.set_duration(dur as f32);
        app.set_position_text(format_time(pos as u64).into());
        app.set_duration_text(format_time(dur as u64).into());
        app.set_paused(mpv.get_property("pause").unwrap_or(true));
        app.set_muted(mpv.get_property("mute").unwrap_or(false));
        if let Ok(title) = mpv.get_property::<String>("media-title") {
            app.set_media_title(title.into());
        }
    });

    app.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::format_time;

    #[test]
    fn formats_time() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(65), "1:05");
        assert_eq!(format_time(3600), "1:00:00");
        assert_eq!(format_time(3725), "1:02:05");
    }
}
