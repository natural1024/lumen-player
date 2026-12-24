use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;

use crate::diag::log as diag_log;
use crate::mpv::{unique_ipc_path, MpvHandle};
use crate::window_host;

/// Locate the mpv executable.
/// Priority: LUMEN_MPV_PATH env var -> portable install under the user profile
/// (including one nested directory level, as shipped by shinchiro 7z builds)
/// -> plain `mpv` resolved through PATH.
pub fn find_mpv() -> String {
    if let Ok(p) = std::env::var("LUMEN_MPV_PATH") {
        if Path::new(&p).is_file() {
            return p;
        }
    }

    if let Ok(home) = std::env::var("USERPROFILE") {
        let root = PathBuf::from(home).join("mpv-portable");
        let candidates = [root.join("mpv.exe")];
        for c in &candidates {
            if c.is_file() {
                return c.to_string_lossy().to_string();
            }
        }
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let c = entry.path().join("mpv.exe");
                if c.is_file() {
                    return c.to_string_lossy().to_string();
                }
            }
        }
    }

    "mpv".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaybackSnapshot {
    pub status: String,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub speed: f64,
    pub fullscreen: bool,
    pub hwdec: String,
    pub vo: String,
    pub eof_reached: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: "idle".into(),
            position: 0.0,
            duration: 0.0,
            volume: 80.0,
            speed: 1.0,
            fullscreen: false,
            hwdec: "auto-safe".into(),
            vo: "gpu-next".into(),
            eof_reached: false,
        }
    }
}

pub struct AppState {
    pub mpv_process: Mutex<Option<Child>>,
    pub mpv: Mutex<Option<MpvHandle>>,
    pub db: Mutex<Option<Connection>>,
    pub current_path: Mutex<String>,
    pub snapshot: Mutex<PlaybackSnapshot>,
    /// HWND of the mpv child window (as usize) once embedded; 0 if not embedded.
    pub mpv_hwnd: Mutex<usize>,
    /// HWND of the main Tauri window used as the embed parent.
    pub window_hwnd: Mutex<usize>,
    /// HWND of the Win32 video-host child window we create inside the main
    /// window and hand to mpv via `--wid`. 0 until `attach_mpv` runs.
    pub video_host_hwnd: Mutex<usize>,
    /// Guards the one-time synthesis init so a duplicate `start_synthesis`
    /// (e.g. React StrictMode double-mount, or a user retry racing the first
    /// call) can never create a second host child window or spawn a second
    /// mpv process.
    pub synth_init: Mutex<bool>,
    /// 启动时从命令行参数解析出的待打开视频路径（「用 LUMEN Player 打开文件」）。
    /// setup 阶段写入，前端 app_ready 时通过 take_open_path 命令取走。
    pub pending_open_path: Mutex<Option<String>>,
}

/// `AppState` is shared across blocking threads via `Arc`. Clone bumps the
/// refcount of every mutex-protected field so a single `State<'_, AppState>`
/// handle can be moved into `spawn_blocking` closures without borrowing issues.
pub type SharedState = std::sync::Arc<AppState>;

impl AppState {
    pub fn shared() -> SharedState {
        std::sync::Arc::new(Self::new())
    }
}

impl AppState {
    pub fn new() -> Self {
        Self {
            mpv_process: Mutex::new(None),
            mpv: Mutex::new(None),
            db: Mutex::new(None),
            current_path: Mutex::new(String::new()),
            snapshot: Mutex::new(PlaybackSnapshot::default()),
            mpv_hwnd: Mutex::new(0),
            window_hwnd: Mutex::new(0),
            video_host_hwnd: Mutex::new(0),
            synth_init: Mutex::new(false),
            pending_open_path: Mutex::new(None),
        }
    }

    pub fn init_database(&self, dir: &PathBuf) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let conn = Connection::open(dir.join("lumen.db")).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS playlist (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL,
                duration REAL NOT NULL DEFAULT 0,
                progress REAL NOT NULL DEFAULT 0,
                added_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS watch_history (
                path TEXT PRIMARY KEY,
                seconds REAL NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY,
                path TEXT NOT NULL UNIQUE,
                added_at INTEGER NOT NULL
            );",
        )
        .map_err(|e| e.to_string())?;
        *self.db.lock().unwrap() = Some(conn);
        Ok(())
    }

    pub fn ensure_mpv(&self) -> Result<(), String> {
        // Idempotency guard: if mpv is already connected AND the host child
        // window already exists, there is nothing to do — a duplicate call
        // (React StrictMode double-mount, a racing retry) must NOT create a
        // second host window or spawn a second mpv process.
        {
            let mpv_ready = self.mpv.lock().unwrap().is_some();
            let host = *self.video_host_hwnd.lock().unwrap();
            if mpv_ready && host != 0 {
                return Ok(());
            }
        }

        let host_hwnd = *self.video_host_hwnd.lock().unwrap();
        diag_log(&format!("ensure_mpv: video_host_hwnd={}", host_hwnd));
        if host_hwnd == 0 {
            return Err("video host child window not created yet".into());
        }

        // Kill any leaked mpv from a previous crashed run so it cannot hold
        // the video surface or a stale IPC pipe.
        if let Ok(mut existing) = self.mpv_process.lock() {
            if let Some(mut p) = existing.take() {
                let _ = p.kill();
                let _ = p.wait();
            }
        }

        // mpv is spawned with the *video host child window* HWND directly
        // (`--wid`). We hand mpv our own WS_CHILD window (pushed to the bottom
        // of the z-order), NOT the top-level Tauri window — passing the
        // top-level HWND fails with mpv's "unable to create window!" because
        // its client area is occupied by wry's own WRY_WEBVIEW child.
        let ipc_path = unique_ipc_path();
        let child = Command::new(find_mpv())
            .args([
                "--idle=yes",
                "--vo=gpu-next",
                "--hwdec=auto-safe",
                "--keep-open=yes",
                "--input-terminal=no",
                "--osd-level=0",
            ])
            .arg(format!("--wid={}", host_hwnd))
            .arg(format!("--input-ipc-server={}", ipc_path))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("failed to spawn mpv: {}", e))?;

        *self.mpv_process.lock().unwrap() = Some(child);

        for _ in 0..40 {
            thread::sleep(Duration::from_millis(50));
            if let Ok(handle) = MpvHandle::connect_at(&ipc_path) {
                *self.mpv.lock().unwrap() = Some(handle);
                diag_log(&format!("ensure_mpv: mpv connected via {}", ipc_path));
                return Ok(())
            }
        }
        diag_log("ensure_mpv: mpv IPC pipe did NOT become available (timeout)");
        Err("mpv IPC pipe did not become available".into())
    }

    /// Embed the mpv video surface into the given top-level window HWND.
    ///
    /// Creates a Win32 child "video host" window inside the top-level window,
    /// pushes it to the bottom of the z-order, and hands its HWND to mpv via
    /// `--wid`. Returns the video-host child HWND.
    ///
    /// NOTE: the Win32 child window MUST be created on the main (UI) thread —
    /// a window's message pump lives on its creating thread. This method is
    /// therefore split from `start_mpv` (which may run on a blocking thread).
    pub fn create_video_host(&self, host_hwnd: usize) -> Result<usize, String> {
        *self.window_hwnd.lock().unwrap() = host_hwnd;

        // Idempotency: a duplicate call must not create a second child window.
        // Reuse the existing one (and its already-spawned mpv, if any).
        {
            let existing = *self.video_host_hwnd.lock().unwrap();
            if existing != 0 {
                diag_log(&format!(
                    "create_video_host: already have child hwnd={}, reusing",
                    existing
                ));
                return Ok(existing);
            }
        }

        // Create the video-host child window sized to the top-level client area.
        #[cfg(target_os = "windows")]
        let host_child = {
            let (w, h) = window_host::client_size(host_hwnd);
            window_host::create_host(host_hwnd, w, h)
        };
        #[cfg(not(target_os = "windows"))]
        let host_child: usize = 0;

        if host_child == 0 {
            diag_log("create_video_host: create_host returned 0 (failed)");
            return Err("failed to create video host window".into());
        }
        *self.video_host_hwnd.lock().unwrap() = host_child;
        *self.mpv_hwnd.lock().unwrap() = host_child;
        diag_log(&format!("create_video_host: child hwnd={}", host_child));
        Ok(host_child)
    }

    /// Start mpv with `--wid=<video host child>` and connect its IPC pipe.
    /// Safe to run on a blocking thread (spawns a process + sleeps for the
    /// pipe to become available).
    pub fn start_mpv(&self) -> Result<usize, String> {
        self.ensure_mpv()?;
        self.sync_mpv_size();
        let child = *self.video_host_hwnd.lock().unwrap();
        Ok(child)
    }

    /// Resize the video-host child window to match the top-level client area.
    pub fn sync_mpv_size(&self) {
        #[cfg(target_os = "windows")]
        {
            let parent = *self.window_hwnd.lock().unwrap();
            let child = *self.video_host_hwnd.lock().unwrap();
            if parent != 0 && child != 0 {
                window_host::sync_size(parent, child);
            }
        }
    }

    /// Position + size the video-host child window to an exact physical-pixel
    /// rect (x, y, w, h) relative to the top-level window's client area. This
    /// lets the frontend align mpv's video surface precisely with the `.stage`
    /// element instead of covering the whole window (playlist / titlebar /
    /// controls stay visible).
    pub fn set_video_rect(&self, x: i32, y: i32, w: i32, h: i32) {
        #[cfg(target_os = "windows")]
        {
            let child = *self.video_host_hwnd.lock().unwrap();
            if child != 0 && w > 0 && h > 0 {
                window_host::resize_host(child, x, y, w, h);
            }
        }
    }

    /// 切换画中画：把视频子窗口在主窗口嵌入 / 独立置顶浮窗之间切换。
    pub fn set_pip(&self, enabled: bool) -> Result<(), String> {
        #[cfg(target_os = "windows")]
        {
            let child = *self.video_host_hwnd.lock().unwrap();
            let parent = *self.window_hwnd.lock().unwrap();
            if child == 0 || parent == 0 {
                return Err("video surface not ready".into());
            }
            if enabled {
                window_host::enter_pip(child, parent);
            } else {
                window_host::exit_pip(child, parent);
            }
        }
        Ok(())
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        {
            let child = *self.video_host_hwnd.lock().unwrap();
            if child != 0 {
                window_host::destroy_host(child);
            }
        }
        if let Some(mut p) = self.mpv_process.lock().unwrap().take() {
            let _ = p.kill();
        }
    }
}
