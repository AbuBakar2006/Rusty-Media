fn main() {
    // Windows: point at the folder holding mpv.lib (see .github/actions/setup-mpv).
    println!("cargo:rerun-if-env-changed=MPV_LIB_DIR");
    if let Ok(dir) = std::env::var("MPV_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
    }
    slint_build::compile("ui/app.slint").expect("failed to compile Slint UI");
}
