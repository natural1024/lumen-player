mod commands;
mod diag;
mod mpv;
pub mod perf;
mod state;
mod window_host;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(state::AppState::shared())
        .invoke_handler(tauri::generate_handler![
            commands::open_file,
            commands::play,
            commands::pause,
            commands::toggle_play,
            commands::stop,
            commands::seek,
            commands::seek_by,
            commands::set_volume,
            commands::set_speed,
            commands::set_hwdec,
            commands::get_state,
            commands::list_playlist,
            commands::add_to_playlist,
            commands::remove_from_playlist,
            commands::clear_playlist,
            commands::play_playlist_item,
            commands::add_folder,
            commands::list_folders,
            commands::remove_folder,
            commands::list_folder_videos,
            commands::list_subtitles,
            commands::select_subtitle,
            commands::find_local_subtitles,
            commands::get_watch_progress,
            commands::save_watch_progress,
            commands::attach_video,
            commands::start_synthesis,
            commands::sync_video_size,
            commands::set_video_rect,
            commands::app_ready,
            commands::set_pip,
        ])
        .setup(|app| {
            perf::mark("setup begin");
            let state = app.state::<state::SharedState>();
            let dir = app.path().app_data_dir()?;
            state.init_database(&dir).map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
            perf::mark("database initialized");

            // Cache the main window HWND so the mpv embed can target it later.
            #[cfg(target_os = "windows")]
            {
                let win = app.get_webview_window("main");
                if let Some(window) = win {
                    if let Ok(hwnd) = window.hwnd() {
                        *state.window_hwnd.lock().unwrap() = hwnd.0 as usize;
                    }
                }
            }
            perf::mark("window ready (setup complete)");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running LUMEN Player");
}
