//! A panic's message, made safe for the terminal: built from the
//! panic's thread name, location and payload, every line sanitised as
//! one row of text ([`pathlamp_text::sanitise_line`]), so a payload that
//! quotes file content cannot write an escape sequence.
//!
//! The panic hook ([`crate::lifecycle`]) either writes a message to
//! standard error at once or, while the terminal is entered and the
//! panic is on another thread than the one that entered it, keeps it
//! here; the restore routine writes the kept messages, in order, once
//! the terminal is given back.

use std::any::Any;
use std::backtrace::{Backtrace, BacktraceStatus};
use std::io::{self, Write};
use std::panic::PanicHookInfo;
use std::sync::Mutex;
use std::thread;

use pathlamp_text::sanitise_line;

/// Messages kept while the terminal was entered, oldest first.
static KEPT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The message for the panic `info` describes, on the current thread:
/// `thread 'NAME' panicked at FILE:LINE:COLUMN:`, then the payload, then
/// the backtrace when `RUST_BACKTRACE` asks for one; each line
/// sanitised, each ending in a newline.
pub(crate) fn message(info: &PanicHookInfo<'_>) -> String {
    let current = thread::current();
    let name = current.name().unwrap_or("<unnamed>");
    let location = info.location().map_or_else(
        || "an unknown location".to_owned(),
        |location| location.to_string(),
    );
    let mut lines = vec![
        format!("thread '{name}' panicked at {location}:"),
        payload(info.payload()).to_owned(),
    ];
    let backtrace = Backtrace::capture();
    if backtrace.status() == BacktraceStatus::Captured {
        lines.push("stack backtrace:".to_owned());
        lines.extend(backtrace.to_string().lines().map(str::to_owned));
    }
    lines
        .iter()
        .map(|line| sanitise_line(line) + "\n")
        .collect()
}

/// The text a panic was given, as the default hook shows it.
fn payload(payload: &(dyn Any + Send)) -> &str {
    if let Some(text) = payload.downcast_ref::<&str>() {
        text
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text
    } else {
        "Box<dyn Any>"
    }
}

/// Keeps `message` until the terminal is given back.
pub(crate) fn keep(message: String) {
    KEPT.lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(message);
}

/// Writes the kept messages, in order, then `message`, to standard
/// error. A failure to write has nobody to be reported to.
pub(crate) fn write(message: &str) {
    write_kept();
    let mut stderr = io::stderr().lock();
    let _ = stderr.write_all(message.as_bytes());
    let _ = stderr.flush();
}

/// Writes the kept messages, in order, to standard error, and forgets
/// them.
pub(crate) fn write_kept() {
    let kept = std::mem::take(&mut *KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
    if kept.is_empty() {
        return;
    }
    let mut stderr = io::stderr().lock();
    for message in kept {
        let _ = stderr.write_all(message.as_bytes());
    }
    let _ = stderr.flush();
}
