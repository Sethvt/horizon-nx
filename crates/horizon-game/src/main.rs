//! Horizon: native Rust client for Minecraft Java Edition 26.3 gameplay.
// Always and Forever: a release build on Windows is a GUI program, so it never opens a Command
// Prompt window of its own (double-clicked, from a shortcut, or from the launcher). Its output
// still reaches whoever pipes it (the launcher's play log, a server job); a debug build keeps
// the console for development.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

/// Identifies this executable as the game for launcher imports. `main` reads it so the
/// linker keeps it; it carries neither an API version nor a per-build id.
static GAME_IDENTITY: [u8; horizon_mod_package::game_identity::MARK.len()] =
    horizon_mod_package::game_identity::MARK;

/// The windows' title-bar and task-bar icon: the Android app's icon (256 px RGBA, made from
/// `packaging/android/res/mipmap-xxxhdpi/ic_launcher.png`), as the exe's embedded `.ico` is.
static ICON_PNG: &[u8] = include_bytes!("../../../packaging/icons/always-and-forever.png");

fn main() {
    horizon_guest_stack::run_main(|| {
        std::hint::black_box(&GAME_IDENTITY);
        horizon_game::set_icon_png(ICON_PNG);
        horizon_game::main();
    });
}
