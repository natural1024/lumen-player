use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

/// Build a process-unique IPC path so a leaked mpv from a previous run (which
/// never released the default pipe) cannot collide with the current instance.
/// Multiple mpv processes contending for one named pipe make `request()`
/// responses cross-wire and block forever.
pub fn unique_ipc_path() -> String {
    format!(r"\\.\pipe\lumen-mpv-{}", std::process::id())
}

/// A request sent to the dedicated mpv I/O thread.
struct Pending {
    /// Serialized JSON command line (already `\n`-terminated).
    payload: String,
    /// Responder channel; the I/O thread sends back the matched `data` value.
    reply: std::sync::mpsc::Sender<Result<Value, String>>,
}

/// mpv client. All actual pipe I/O happens on a single dedicated background
/// thread owned by this handle, so `request()` never needs `&mut self` and
/// never contends on a lock — it simply sends a command and waits on a
/// per-call oneshot channel. This removes the lock-contention deadlock where a
/// 250ms polling loop could hold the handle's mutex for a full second (one
/// `request()` timeout) and starve every other command.
#[derive(Clone)]
pub struct MpvHandle {
    /// Command sender. `None` if the I/O thread has died.
    tx: Arc<Mutex<Option<std::sync::mpsc::Sender<Pending>>>>,
    next_id: Arc<Mutex<i64>>,
}

impl MpvHandle {
    pub fn connect_at(ipc_path: &str) -> Result<Self, String> {
        // IMPORTANT: mpv's IPC named pipe is in *message mode*
        // (PIPE_TYPE_MESSAGE). On a message-mode pipe you cannot split reading
        // and writing across two handles obtained via `File::try_clone()` —
        // the cloned handle never receives data (verified by a standalone
        // probe: `try_clone` reader blocks forever while a single handle that
        // writes-then-reads works). So we keep a SINGLE File and do all I/O
        // sequentially on one thread.
        let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .open(ipc_path)
            .map_err(|e| format!("cannot connect mpv pipe: {}", e))?;

        let (cmd_tx, cmd_rx) = mpsc::channel::<Pending>();
        let tx_guard: Arc<Mutex<Option<std::sync::mpsc::Sender<Pending>>>> =
            Arc::new(Mutex::new(Some(cmd_tx)));

        {
            let tx_guard = Arc::clone(&tx_guard);
            thread::spawn(move || {
                if let Err(e) = run_io_loop(pipe, cmd_rx) {
                    // Mark the handle dead so future `request()` calls fail fast
                    // instead of blocking on a closed channel.
                    let _ = tx_guard.lock().map(|mut g| g.take());
                    let _ = e;
                }
            });
        }

        Ok(Self {
            tx: tx_guard,
            next_id: Arc::new(Mutex::new(0)),
        })
    }

    pub fn request(&self, command: Value) -> Result<Value, String> {
        let mut payload = command;
        let id = {
            let mut g = self.next_id.lock().unwrap();
            *g += 1;
            *g
        };
        payload["request_id"] = json!(id);

        let mut line = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
        line.push('\n');

        // Log the command verb for diagnosis (which command hangs).
        let verb = payload
            .get("command")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("?")
            .to_string();
        crate::diag::log(&format!("mpv request #{} verb={}", id, verb));

        let (reply_tx, reply_rx) = mpsc::channel::<Result<Value, String>>();

        // Send the pending request to the I/O thread.
        {
            let guard = self.tx.lock().unwrap();
            let tx = guard
                .as_ref()
                .ok_or("mpv I/O thread is not running")?
                .clone();
            tx.send(Pending {
                payload: line,
                reply: reply_tx,
            })
            .map_err(|_| "mpv I/O thread has exited".to_string())?;
        }

        // Wait for the matched response. Use a bounded timeout so a slow mpv
        // (e.g. idle state where a property never resolves) cannot block us
        // indefinitely; callers poll at most this long.
        match reply_rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(res) => {
                crate::diag::log(&format!("mpv request #{} got response", id));
                res
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                crate::diag::log(&format!("mpv request #{} TIMED OUT (verb={})", id, verb));
                Err("mpv request timed out".into())
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                crate::diag::log(&format!("mpv request #{} channel closed", id));
                Err("mpv I/O thread closed".into())
            }
        }
    }

    pub fn open(&self, path: &str) -> Result<(), String> {
        self.request(json!({ "command": ["loadfile", path, "replace"] }))?;
        Ok(())
    }

    pub fn play(&self) -> Result<(), String> {
        self.request(json!({ "command": ["set_property", "pause", false] }))?;
        Ok(())
    }

    pub fn pause(&self) -> Result<(), String> {
        self.request(json!({ "command": ["set_property", "pause", true] }))?;
        Ok(())
    }

    pub fn toggle_pause(&self) -> Result<(), String> {
        self.request(json!({ "command": ["cycle", "pause"] }))?;
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        self.request(json!({ "command": ["stop"] }))?;
        Ok(())
    }

    pub fn seek(&self, seconds: f64) -> Result<(), String> {
        self.request(json!({ "command": ["seek", seconds, "absolute"] }))?;
        Ok(())
    }

    pub fn seek_by(&self, delta: f64) -> Result<(), String> {
        self.request(json!({ "command": ["seek", delta, "relative"] }))?;
        Ok(())
    }

    pub fn set_volume(&self, volume: f64) -> Result<(), String> {
        self.request(json!({ "command": ["set_property", "volume", volume] }))?;
        Ok(())
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        self.request(json!({ "command": ["set_property", "speed", speed] }))?;
        Ok(())
    }

    pub fn set_hwdec(&self, mode: &str) -> Result<(), String> {
        self.request(json!({ "command": ["set_property", "hwdec", mode] }))?;
        Ok(())
    }

    pub fn get_property(&self, name: &str) -> Result<Value, String> {
        self.request(json!({ "command": ["get_property", name] }))
    }
}

/// Single-threaded pipe I/O loop. mpv's IPC pipe is message-mode, so all I/O
/// must happen sequentially on ONE handle: for each incoming command we write
/// it, then read lines (skipping unsolicited events) until the response whose
/// `request_id` matches, then reply to the caller. All I/O happens on ONE
/// handle (mpv's IPC pipe is message-mode; splitting read/write across cloned
/// handles never delivers data). We poll with `PeekNamedPipe` + a deadline so
/// a missing response (idle mpv) times out instead of blocking forever.
fn run_io_loop(pipe: std::fs::File, cmd_rx: Receiver<Pending>) -> Result<(), String> {
    // Pending requests keyed by request_id. mpv replies in order, but events
    // without a request_id arrive interleaved, so we match by id defensively.
    let mut pending: std::collections::VecDeque<(i64, std::sync::mpsc::Sender<Result<Value, String>>)> =
        std::collections::VecDeque::new();

    let mut pipe = pipe;

    loop {
        // Block until a new command arrives.
        let p = match cmd_rx.recv() {
            Ok(p) => p,
            Err(_) => return Err("mpv command channel closed".into()),
        };

        // Write the command to the pipe (message mode: one write = one message).
        crate::diag::log(&format!("mpv io: writing {}", p.payload.trim_end()));
        if pipe.write_all(p.payload.as_bytes()).is_err() || pipe.flush().is_err() {
            let _ = p.reply.send(Err("mpv write failed".into()));
            return Err("mpv write failed".into());
        }

        // Recover the request_id from the payload we just wrote.
        let id = serde_json::from_str::<Value>(p.payload.trim_end())
            .ok()
            .and_then(|v| v.get("request_id").and_then(Value::as_i64))
            .unwrap_or(-1);
        pending.push_back((id, p.reply));

        // Read responses until we match this request_id (or hit a timeout).
        let deadline = std::time::Instant::now() + Duration::from_millis(1000);
        let mut buf = String::new();
        'read: loop {
            // Poll for available bytes without blocking.
            let avail = peek_available(&pipe);
            if avail == 0 {
                if std::time::Instant::now() >= deadline {
                    crate::diag::log(&format!("mpv io: timeout waiting #{}", id));
                    if let Some(pos) = pending.iter().position(|(pid, _)| *pid == id) {
                        if let Some((_, tx)) = pending.remove(pos) {
                            let _ = tx.send(Err("mpv request timed out".into()));
                        }
                    }
                    break 'read;
                }
                thread::sleep(Duration::from_millis(1));
                continue;
            }

            // Read one line.
            buf.clear();
            match read_line_msg(&mut pipe, &mut buf) {
                Ok(0) => {
                    crate::diag::log("mpv io: pipe EOF");
                    while let Some((_, tx)) = pending.pop_front() {
                        let _ = tx.send(Err("mpv pipe closed".into()));
                    }
                    return Err("mpv pipe closed".into());
                }
                Ok(_) => {
                    let line = buf.trim_end().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    let value = match serde_json::from_str::<Value>(&line) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let rid = value.get("request_id").and_then(Value::as_i64);
                    if let Some(rid) = rid {
                        crate::diag::log(&format!("mpv io: got response #{}", rid));
                        if let Some(pos) = pending.iter().position(|(pid, _)| *pid == rid) {
                            if let Some((_, tx)) = pending.remove(pos) {
                                let data = value.get("data").cloned().unwrap_or(Value::Null);
                                let _ = tx.send(Ok(data));
                            }
                        }
                        if rid == id {
                            break 'read;
                        }
                    } else {
                        crate::diag::log(&format!("mpv io: event {}", line));
                    }
                }
                Err(e) => {
                    crate::diag::log(&format!("mpv io: read error: {}", e));
                    return Err(format!("mpv read error: {}", e));
                }
            }
        }
    }
}

/// Number of bytes currently available on the pipe (non-blocking check).
#[cfg(target_os = "windows")]
fn peek_available(pipe: &std::fs::File) -> u32 {
    use std::os::windows::io::AsRawHandle;
    unsafe {
        let mut avail: u32 = 0;
        let ok = windows_sys::Win32::System::Pipes::PeekNamedPipe(
            pipe.as_raw_handle() as _,
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut avail,
            std::ptr::null_mut(),
        );
        if ok != 0 {
            avail
        } else {
            // On error, assume no data (the read will surface the real error).
            0
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn peek_available(_pipe: &std::fs::File) -> u32 {
    0
}

/// Read a single newline-terminated line from the pipe WITHOUT a buffering
/// reader. Reads one byte at a time until '\n' or EOF, so we never over-read
/// past the response into a buffered region that would hide it.
fn read_line_msg(pipe: &mut std::fs::File, out: &mut String) -> std::io::Result<usize> {
    use std::io::Read;
    let mut byte = [0u8; 1];
    let mut total = 0usize;
    loop {
        match pipe.read(&mut byte) {
            Ok(0) => return Ok(total), // EOF
            Ok(_) => {
                total += 1;
                if byte[0] == b'\n' {
                    return Ok(total);
                }
                out.push(byte[0] as char);
            }
            Err(e) => {
                if total > 0 {
                    return Ok(total);
                }
                return Err(e);
            }
        }
    }
}

