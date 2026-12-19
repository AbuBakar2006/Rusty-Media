#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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

fn main() -> Result<(), slint::PlatformError> {
    let app = AppWindow::new()?;
    app.set_status(format!("Rusty Media v{}", env!("CARGO_PKG_VERSION")).into());
    app.run()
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
