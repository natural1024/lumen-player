#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    lumen_player_lib::perf::init();

    // T0.3: unconditionally emit a "process started" line so we can confirm
    // main() is reached even before tracing / setup initialize.
    lumen_player_lib::perf::mark("process started (main entry)");

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    lumen_player_lib::run()
}
