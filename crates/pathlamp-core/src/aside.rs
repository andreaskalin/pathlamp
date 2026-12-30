//! Freeing what is large off the calling thread.

use std::sync::{Arc, Mutex};

/// Drops `value` on a thread of its own, or in place when none starts, so
/// that freeing it costs the main loop nothing: a document of 10 MB in short
/// lines is hundreds of thousands of blocks. Not part of the command API.
pub fn drop_aside<T: Send + 'static>(value: T) {
    let slot = Arc::new(Mutex::new(Some(value)));
    let taken = Arc::clone(&slot);
    let spawned = std::thread::Builder::new()
        .name("drop".into())
        .spawn(move || drop(taken.lock().unwrap_or_else(|e| e.into_inner()).take()));
    if spawned.is_err() {
        drop(slot.lock().unwrap_or_else(|e| e.into_inner()).take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_aside_drops_the_value_off_the_calling_thread() {
        struct Noted(std::sync::mpsc::Sender<std::thread::ThreadId>);
        impl Drop for Noted {
            fn drop(&mut self) {
                let _ = self.0.send(std::thread::current().id());
            }
        }
        let (sender, dropped) = std::sync::mpsc::channel();
        drop_aside(Noted(sender));
        let on = dropped
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("the value is dropped");
        assert_ne!(on, std::thread::current().id());
    }
}
