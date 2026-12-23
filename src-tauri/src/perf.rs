//! Cold-start timing instrumentation (T0.3 baseline measurement).
//!
//! Records the process start instant once, then lets any stage call `mark()`
//! to append a "T+<ms>" line to the diagnostic log. This gives an objective
//! "process start -> window created / webview ready" timeline without needing
//! an external profiler.

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// Call once at the very top of `main()` to anchor the timeline.
pub fn init() {
    let _ = START.set(Instant::now());
}

/// Append a "T+<ms>" milestone to the diagnostic log.
pub fn mark(label: &str) {
    let t = START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
    crate::diag::log(&format!("perf: T+{}ms {}", t, label));
}
