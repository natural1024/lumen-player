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
            commands::take_open_path,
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

            // 处理「用 LUMEN Player 打开视频文件」：Windows 文件关联会把视频
            // 路径作为命令行参数（argv[1]）传给本进程。解析出存在的视频文件，
            // 缓存下来，待前端 WebView 就绪后再 emit 给前端加载。
            // （注意：Windows 上 RunEvent::Opened 仅 macOS/iOS/Android 可用，
            //  因此这里直接读命令行参数，这是 Windows 文件关联的标准机制。）
            let opener_path = std::env::args()
                .skip(1)
                .find(|a| {
                    let p = std::path::Path::new(a);
                    p.is_file() && !a.starts_with('-')
                });
            if let Some(p) = opener_path {
                *state.pending_open_path.lock().unwrap() = Some(p);
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running LUMEN Player");
}
