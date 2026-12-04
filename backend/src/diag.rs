//! Opt-in diagnostics on stderr (`--verbose`). Never pass tokens here.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

pub fn log(message: impl AsRef<str>) {
    if is_enabled() {
        eprintln!("claude-usage-backend: {}", message.as_ref());
    }
}
