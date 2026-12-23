//! Serialized diagnostic logging for GUI builds (no console; tracing is not
//! configured). Every line is written under a global lock so concurrent
//! `spawn_blocking` threads cannot interleave / drop lines, which previously
//! produced garbled output like `[[1797879779] ] start_synthesis...` and made
//! the log unreliable for debugging.

use std::io::Write;
use std::sync::Mutex;
use std::sync::OnceLock;

static LOG_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn lock() -> &'static Mutex<()> {
    LOG_LOCK.get_or_init(|| Mutex::new(()))
}

fn timestamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}

/// Append one line to the diagnostic log. Thread-safe.
pub fn log(msg: &str) {
    let _guard = lock().lock().unwrap();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(r"C:\Users\naturalshen\lumen-diag.log")
    {
        let _ = writeln!(f, "[{}] {}", timestamp(), msg);
    }
}
