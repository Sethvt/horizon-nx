//! The official game executable (docs/layers.md, "How a Horizon crate plugs in").
// Always and Forever: a release build on Windows is a GUI program, so it never opens a Command
// Prompt window of its own (double-clicked, from a shortcut, or from the launcher). Its output
// still reaches whoever pipes it (the launcher's play log, a server job); a debug build keeps
// the console for development.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![forbid(unsafe_code)]

/// The game identity marker for launcher imports, retained by `main`.
static GAME_IDENTITY: [u8; horizon_game::GAME_IDENTITY.len()] = horizon_game::GAME_IDENTITY;

fn main() {
    horizon_game::run_main(|| {
        std::hint::black_box(&GAME_IDENTITY);
        horizon_official::register();
        horizon_game::main();
    });
}
