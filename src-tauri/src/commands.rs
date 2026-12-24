use std::time::{SystemTime, UNIX_EPOCH};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use uuid::Uuid;

use crate::diag::log as diag_log;
use crate::state::{PlaybackSnapshot, SharedState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaInfo {
    pub path: String,
    pub title: String,
    pub duration: f64,
    pub width: i64,
    pub height: i64,
    pub codec: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub id: String,
    pub path: String,
    pub title: String,
    pub duration: f64,
    pub progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub id: i64,
    pub label: String,
    pub language: String,
    pub selected: bool,
}

/// 置顶文件夹条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderItem {
    pub id: String,
    pub path: String,
    pub name: String,
}

/// 文件夹下的视频文件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderVideo {
    pub path: String,
    pub title: String,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn title_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

fn get_number(state: &SharedState, prop: &str) -> f64 {
    let mpv = {
        let guard = state.mpv.lock().unwrap();
        guard.clone()
    };
    match mpv {
        Some(mpv) => match mpv.get_property(prop) {
            Ok(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
            _ => 0.0,
        },
        None => 0.0,
    }
}

fn get_bool(state: &SharedState, prop: &str) -> bool {
    let mpv = {
        let guard = state.mpv.lock().unwrap();
        guard.clone()
    };
    match mpv {
        Some(mpv) => match mpv.get_property(prop) {
            Ok(Value::Bool(b)) => b,
            _ => false,
        },
        None => false,
    }
}

#[tauri::command]
pub async fn open_file(path: String, state: State<'_, SharedState>) -> Result<MediaInfo, String> {
    let state = state.inner().clone();
    let path_diag = path.clone();
    tokio::task::spawn_blocking(move || {
        state.ensure_mpv()?;
        diag_log(&format!("open_file: sending loadfile for {}", path_diag));
        {
            let guard = state.mpv.lock().unwrap();
            let mpv = guard.as_ref().ok_or("mpv unavailable")?;
            mpv.open(&path)?;
            // loadfile 不会重置 mpv 的 pause 属性：若此前处于暂停态，
            // 切到新文件后仍会停在暂停画面。显式 play() 保证点选列表项即播放。
            mpv.play()?;
        }
        diag_log("open_file: loadfile + play sent");
        *state.current_path.lock().unwrap() = path.clone();
        state.snapshot.lock().unwrap().status = "playing".into();

        // loadfile is async: mpv needs a moment to open + decode before
        // `duration`/`width`/`height` become valid. Poll for readiness up to
        // ~2s so the returned MediaInfo carries real values instead of 0s.
        let mut duration = 0.0f64;
        for _ in 0..20 {
            duration = get_number(&state, "duration");
            if duration > 0.0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        // 续播：读取历史进度，若上次停靠点离结尾足够远（>5s），则从该处继续，
        // 否则从 0 开始（避免「看完又打开」直接卡在结尾）。市面播放器通用行为。
        {
            let resume = {
                let db = state.db.lock().unwrap();
                db.as_ref()
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT seconds FROM watch_history WHERE path = ?1",
                            params![path],
                            |r| r.get::<_, f64>(0),
                        )
                        .ok()
                    })
                    .unwrap_or(0.0)
            };
            if resume > 5.0 && duration > 0.0 && resume < duration - 5.0 {
                diag_log(&format!("open_file: resuming from {}s", resume));
                let guard = state.mpv.lock().unwrap();
                if let Some(mpv) = guard.as_ref() {
                    let _ = mpv.seek(resume);
                }
            }
        }

        let width = get_number(&state, "width") as i64;
        let height = get_number(&state, "height") as i64;
        let codec: String = {
            let guard = state.mpv.lock().unwrap();
            match guard.as_ref().and_then(|m| m.get_property("video-format").ok()) {
                Some(Value::String(s)) => s,
                _ => "unknown".into(),
            }
        };
        diag_log(&format!("open_file: duration={} {}x{} codec={}", duration, width, height, codec));

        let info = MediaInfo {
            title: title_from_path(&path),
            path,
            duration,
            width,
            height,
            codec,
        };

        {
            let db = state.db.lock().unwrap();
            if let Some(conn) = db.as_ref() {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO playlist (id, path, title, duration, added_at) VALUES (?1,?2,?3,?4,?5)",
                    params![Uuid::new_v4().to_string(), info.path, info.title, info.duration, now()],
                );
            }
        }
        Ok(info)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn play(state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.ensure_mpv()?;
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.play()?;
        state.snapshot.lock().unwrap().status = "playing".into();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn pause(state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.pause()?;
        state.snapshot.lock().unwrap().status = "paused".into();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn toggle_play(state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.ensure_mpv()?;
        let mpv = state.mpv.lock().unwrap();
        let mpv = mpv.as_ref().ok_or("mpv unavailable")?;

        // 播放结束停在最后一帧（eof-reached）时，再点播放 = 从头重播：
        // 先 seek 到 0 再取消暂停，而不是 toggle_pause（否则会卡在结尾无内容可播）。
        let eof = matches!(mpv.get_property("eof-reached"), Ok(Value::Bool(true)));
        if eof {
            mpv.seek(0.0)?;
            mpv.play()?;
        } else {
            mpv.toggle_pause()?;
        }

        let mut snap = state.snapshot.lock().unwrap();
        snap.status = if snap.status == "playing" { "paused" } else { "playing" }.into();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn stop(state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.stop()?;
        state.snapshot.lock().unwrap().status = "stopped".into();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn seek(seconds: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.seek(seconds)?;
        state.snapshot.lock().unwrap().position = seconds;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn seek_by(delta: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.seek_by(delta)?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_volume(volume: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.set_volume(volume)?;
        state.snapshot.lock().unwrap().volume = volume;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_speed(speed: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.set_speed(speed)?;
        state.snapshot.lock().unwrap().speed = speed;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_hwdec(mode: String, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.mpv.lock().unwrap().as_ref().ok_or("mpv unavailable")?.set_hwdec(&mode)?;
        state.snapshot.lock().unwrap().hwdec = mode;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_state(state: State<'_, SharedState>) -> Result<PlaybackSnapshot, String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        // If no media is loaded yet, mpv is in --idle state and every
        // get_property call would block up to 1s (the request timeout). Return
        // the cached snapshot immediately so the 250ms UI poll never holds the
        // mpv lock / blocking-thread-pool hostage.
        let loaded = !state.current_path.lock().unwrap().is_empty();
        if !loaded {
            return Ok(state.snapshot.lock().unwrap().clone());
        }

        let position = get_number(&state, "time-pos");
        let duration = get_number(&state, "duration");
        let volume = get_number(&state, "volume");
        let speed = get_number(&state, "speed");
        let eof_reached = get_bool(&state, "eof-reached");
        let mut snap = state.snapshot.lock().unwrap();
        snap.position = position;
        snap.duration = duration;
        snap.volume = volume;
        snap.speed = speed;
        snap.eof_reached = eof_reached;
        // 播放自然结束（keep-open 停在结尾帧）在语义上等同暂停，修正 status
        // 让 UI 正确显示「播放」按钮（点按 = 从头重播，见 toggle_play）。
        if eof_reached {
            snap.status = "paused".into();
        }
        Ok(snap.clone())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn list_playlist(state: State<'_, SharedState>) -> Result<Vec<PlaylistItem>, String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    let mut stmt = conn
        .prepare("SELECT id, path, title, duration, progress FROM playlist ORDER BY added_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(PlaylistItem {
                id: row.get(0)?,
                path: row.get(1)?,
                title: row.get(2)?,
                duration: row.get(3)?,
                progress: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_to_playlist(path: String, state: State<'_, SharedState>) -> Result<PlaylistItem, String> {
    let item = PlaylistItem {
        id: Uuid::new_v4().to_string(),
        title: title_from_path(&path),
        path,
        duration: 0.0,
        progress: 0.0,
    };
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute(
        "INSERT OR IGNORE INTO playlist (id, path, title, duration, added_at) VALUES (?1,?2,?3,?4,?5)",
        params![item.id, item.path, item.title, item.duration, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(item)
}

#[tauri::command]
pub fn remove_from_playlist(id: String, state: State<'_, SharedState>) -> Result<(), String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute("DELETE FROM playlist WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn clear_playlist(state: State<'_, SharedState>) -> Result<(), String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute("DELETE FROM playlist", []).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn play_playlist_item(id: String, state: State<'_, SharedState>) -> Result<MediaInfo, String> {
    let path: String = {
        let db = state.db.lock().unwrap();
        let conn = db.as_ref().ok_or("database unavailable")?;
        conn.query_row("SELECT path FROM playlist WHERE id = ?1", params![id], |r| r.get(0))
            .map_err(|e| e.to_string())?
    };
    open_file(path, state).await
}

#[tauri::command]
pub async fn list_subtitles(state: State<'_, SharedState>) -> Result<Vec<SubtitleTrack>, String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        let guard = state.mpv.lock().unwrap();
        let mpv = guard.as_ref().ok_or("mpv unavailable")?;
        let tracks = mpv
            .get_property("track-list")
            .map_err(|e| e.to_string())?;
        let mut result = Vec::new();
        if let Some(arr) = tracks.as_array() {
            for (i, t) in arr.iter().enumerate() {
                if t.get("type").and_then(Value::as_str) == Some("sub") {
                    result.push(SubtitleTrack {
                        id: t.get("id").and_then(Value::as_i64).unwrap_or(i as i64),
                        label: t.get("title").and_then(Value::as_str).unwrap_or("Subtitle").into(),
                        language: t.get("lang").and_then(Value::as_str).unwrap_or("und").into(),
                        selected: t.get("selected").and_then(Value::as_bool).unwrap_or(false),
                    });
                }
            }
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn select_subtitle(id: i64, state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state
            .mpv
            .lock()
            .unwrap()
            .as_ref()
            .ok_or("mpv unavailable")?
            .request(serde_json::json!({ "command": ["set_property", "sid", id] }))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn find_local_subtitles(video_path: String, state: State<'_, SharedState>) -> Result<Vec<SubtitleTrack>, String> {
    let _ = &state;
    let path = std::path::Path::new(&video_path);
    let dir = path.parent().ok_or("no parent directory")?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let mut found = Vec::new();
    let mut id = 1i64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.to_lowercase().starts_with(&stem.to_lowercase())
                && [".srt", ".ass", ".ssa", ".vtt"].iter().any(|ext| name.to_lowercase().ends_with(ext))
            {
                found.push(SubtitleTrack {
                    id,
                    label: name.clone(),
                    language: "und".into(),
                    selected: false,
                });
                id += 1;
            }
        }
    }
    Ok(found)
}

#[tauri::command]
pub fn get_watch_progress(path: String, state: State<'_, SharedState>) -> Result<f64, String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    let seconds: f64 = conn
        .query_row("SELECT seconds FROM watch_history WHERE path = ?1", params![path], |r| r.get(0))
        .unwrap_or(0.0);
    Ok(seconds)
}

#[tauri::command]
pub fn save_watch_progress(path: String, seconds: f64, state: State<'_, SharedState>) -> Result<(), String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute(
        "INSERT INTO watch_history (path, seconds, updated_at) VALUES (?1,?2,?3)
         ON CONFLICT(path) DO UPDATE SET seconds=excluded.seconds, updated_at=excluded.updated_at",
        params![path, seconds, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Embed the mpv video surface into the main window (P0.1).
///
/// `hwnd` is the host window handle as a decimal string. When empty, the
/// backend resolves the HWND from the app handle.
///
/// Runs on a blocking thread: spawning mpv, opening the IPC named pipe and
/// reparenting the video window are all synchronous operations that would
/// otherwise freeze the UI thread (window shows "not responding").
#[tauri::command]
pub async fn attach_video(
    hwnd: String,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> Result<usize, String> {
    let host = if hwnd.is_empty() {
        resolve_main_hwnd(&app)?
    } else {
        hwnd.parse().map_err(|_| "invalid hwnd".to_string())?
    };
    if host == 0 {
        return Err("main window handle not available yet".into());
    }
    let state = state.inner().clone();
    // Create the Win32 child window on the main thread (window message pump
    // must live on its creating thread). The closure must return (), so we
    // shuttle the result back through a channel.
    let (tx, rx) = std::sync::mpsc::channel();
    let state_main = state.clone();
    app.run_on_main_thread(move || {
        let r = state_main.create_video_host(host);
        let _ = tx.send(r);
    })
    .map_err(|e| e.to_string())?;
    let host_child = rx.recv().map_err(|e| e.to_string())??;
    // Then start mpv on a blocking thread.
    let state2 = state.clone();
    tokio::task::spawn_blocking(move || {
        let _ = host_child;
        state2.start_mpv()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Start video synthesis: ensure mpv is running and embed its surface into
/// the main window (P0.1). Returns the mpv child HWND.
#[tauri::command]
pub async fn start_synthesis(
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> Result<usize, String> {
    // Atomic idempotency: React StrictMode (dev) double-mounts effects, which
    // calls startSynthesis() twice. The first call owns initialization; the
    // second must return the already-created host instead of spawning a second
    // mpv / second child window.
    {
        let mut guard = state.synth_init.lock().unwrap();
        if *guard {
            let existing = *state.video_host_hwnd.lock().unwrap();
            diag_log(&format!("start_synthesis: already initialized, returning {}", existing));
            return Ok(existing);
        }
        *guard = true;
    }

    let host = resolve_main_hwnd(&app)?;
    tracing::info!("start_synthesis: host hwnd = {}", host);
    diag_log(&format!("start_synthesis called, host_hwnd={}", host));
    if host == 0 {
        diag_log("start_synthesis: host hwnd is 0, aborting");
        *state.synth_init.lock().unwrap() = false; // allow retry
        return Err("main window handle not available".into());
    }
    let state = state.inner().clone();
    // Step 1: create the Win32 video-host child window on the main thread.
    let (tx, rx) = std::sync::mpsc::channel();
    let state_main = state.clone();
    app.run_on_main_thread(move || {
        let r = state_main.create_video_host(host);
        let _ = tx.send(r);
    })
    .map_err(|e| e.to_string())?;
    let host_child = match rx.recv() {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            *state.synth_init.lock().unwrap() = false; // allow retry
            return Err(e);
        }
        Err(e) => {
            *state.synth_init.lock().unwrap() = false; // allow retry
            return Err(e.to_string());
        }
    };
    // Step 2: spawn mpv + connect its IPC pipe on a blocking thread.
    let state2 = state.clone();
    let result = match tokio::task::spawn_blocking(move || {
        let _ = host_child;
        state2.start_mpv()
    })
    .await
    {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            *state.synth_init.lock().unwrap() = false; // allow retry
            return Err(e);
        }
        Err(e) => {
            *state.synth_init.lock().unwrap() = false; // allow retry
            return Err(e.to_string());
        }
    };
    diag_log(&format!("start_synthesis done, child_hwnd={}", result));
    Ok(result)
}

/// Resolve the main window HWND from the app handle.
#[cfg(target_os = "windows")]
fn resolve_main_hwnd(app: &tauri::AppHandle) -> Result<usize, String> {
    use tauri::Manager;
    let w = app
        .get_webview_window("main")
        .ok_or("main window not found")?;
    let hwnd = w.hwnd().map_err(|e| e.to_string())?;
    Ok(hwnd.0 as usize)
}

#[cfg(not(target_os = "windows"))]
fn resolve_main_hwnd(_app: &tauri::AppHandle) -> Result<usize, String> {
    Ok(0)
}

/// Re-sync the embedded mpv window size to the host client area (P0.1).
#[tauri::command]
pub async fn sync_video_size(state: State<'_, SharedState>) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || state.sync_mpv_size())
        .await
        .map_err(|e| e.to_string())
}

/// Position + size the embedded mpv surface to an exact physical-pixel rect
/// relative to the top-level window's client area. `x`/`y`/`w`/`h` are in
/// physical pixels (the frontend multiplies CSS px by devicePixelRatio).
#[tauri::command]
pub async fn set_video_rect(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    let state = state.inner().clone();
    tokio::task::spawn_blocking(move || {
        state.set_video_rect(x, y, w, h);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Called by the frontend once the React app has finished its first render,
/// so we can measure the "interactive" cold-start milestone (T0.3 baseline).
#[tauri::command]
pub fn app_ready() {
    crate::perf::mark("webview interactive (frontend first render)");
}

/// 取走启动时从命令行参数解析出的待打开视频路径（「用 LUMEN Player 打开文件」）。
/// 前端在 app_ready 后调用一次，取出后即清空，避免重复加载。
#[tauri::command]
pub fn take_open_path(state: State<'_, SharedState>) -> Option<String> {
    state.pending_open_path.lock().unwrap().take()
}

/// T2.5 画中画：把嵌入的视频子窗口切换为独立置顶浮窗，或恢复回主窗口。
/// `enabled = true` 进入画中画，`false` 退出。必须在主线程操作窗口。
#[tauri::command]
pub async fn set_pip(
    enabled: bool,
    app: tauri::AppHandle,
    state: State<'_, SharedState>,
) -> Result<(), String> {
    let state = state.inner().clone();
    // 注册 AppHandle，供原生「回到播放器」按钮点击退出时 emit 事件回传前端。
    crate::window_host::set_app_handle(app.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    let s = state.clone();
    app.run_on_main_thread(move || {
        let r = s.set_pip(enabled);
        let _ = tx.send(r);
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

/// 置顶文件夹：新增一个文件夹路径，播放列表「置顶文件夹」分区读取其下视频。
#[tauri::command]
pub fn add_folder(path: String, state: State<'_, SharedState>) -> Result<FolderItem, String> {
    let item = FolderItem {
        id: Uuid::new_v4().to_string(),
        name: title_from_path(&path),
        path,
    };
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute(
        "INSERT OR IGNORE INTO folders (id, path, added_at) VALUES (?1,?2,?3)",
        params![item.id, item.path, now()],
    )
    .map_err(|e| e.to_string())?;
    Ok(item)
}

#[tauri::command]
pub fn list_folders(state: State<'_, SharedState>) -> Result<Vec<FolderItem>, String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    let mut stmt = conn
        .prepare("SELECT id, path FROM folders ORDER BY added_at ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(FolderItem {
                id: row.get(0)?,
                path: row.get(1)?,
                name: title_from_path(&row.get::<_, String>(1)?),
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn remove_folder(id: String, state: State<'_, SharedState>) -> Result<(), String> {
    let db = state.db.lock().unwrap();
    let conn = db.as_ref().ok_or("database unavailable")?;
    conn.execute("DELETE FROM folders WHERE id = ?1", params![id]).map_err(|e| e.to_string())?;
    Ok(())
}

const VIDEO_EXTS: [&str; 10] = ["mkv", "mp4", "avi", "mov", "m2ts", "ts", "webm", "flv", "wmv", "mpg"];

/// 递归扫描目录下的视频文件，最多深入 3 层（depth 从 0 起算，depth >= 3 停止）。
fn scan_videos(dir: &std::path::Path, depth: u32, out: &mut Vec<FolderVideo>) {
    if depth >= 3 {
        return;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            scan_videos(&p, depth + 1, out);
        } else if p.is_file() {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if VIDEO_EXTS.contains(&ext.as_str()) {
                out.push(FolderVideo {
                    title: p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string(),
                    path: p.to_string_lossy().to_string(),
                });
            }
        }
    }
}

/// 扫描置顶文件夹下的视频文件（递归，最多 3 层）。
#[tauri::command]
pub async fn list_folder_videos(folder_id: String, state: State<'_, SharedState>) -> Result<Vec<FolderVideo>, String> {
    let path: String = {
        let db = state.db.lock().unwrap();
        let conn = db.as_ref().ok_or("database unavailable")?;
        conn.query_row("SELECT path FROM folders WHERE id = ?1", params![folder_id], |r| r.get(0))
            .map_err(|e| e.to_string())?
    };
    tokio::task::spawn_blocking(move || {
        let mut videos = Vec::new();
        scan_videos(std::path::Path::new(&path), 0, &mut videos);
        videos.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        Ok(videos)
    })
    .await
    .map_err(|e| e.to_string())?
}
