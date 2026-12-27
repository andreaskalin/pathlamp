//! `lifecycle::caught_panics`: for a panic that the program says it
//! catches neither the hook that was there nor the one of the lifecycle
//! does anything. The hook is the process's, so this file has one test.

use std::cell::Cell;
use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_term::lifecycle;

thread_local! {
    static CATCHES: Cell<bool> = const { Cell::new(false) };
}
static HOOKED: AtomicUsize = AtomicUsize::new(0);
static CLEANED: AtomicUsize = AtomicUsize::new(0);

/// How often `counter` counted a panic that is said to be caught, or not.
fn counted(counter: &AtomicUsize, caught: bool) -> usize {
    let before = counter.load(Ordering::SeqCst);
    CATCHES.set(caught);
    assert!(panic::catch_unwind(|| panic!("a panic")).is_err());
    CATCHES.set(false);
    counter.load(Ordering::SeqCst) - before
}

#[test]
fn no_hook_does_anything_for_a_panic_that_is_caught_and_each_does_for_another() {
    panic::set_hook(Box::new(|_| {
        HOOKED.fetch_add(1, Ordering::SeqCst);
    }));
    lifecycle::caught_panics(|| CATCHES.get());
    for _ in 0..2 {
        assert_eq!(counted(&HOOKED, true), 0, "the hook that was there");
        assert_eq!(counted(&HOOKED, false), 1, "the hook that was there");
    }

    // This installs the hook of the lifecycle.
    lifecycle::on_panic(|| {
        CLEANED.fetch_add(1, Ordering::SeqCst);
    });
    for _ in 0..2 {
        assert_eq!(counted(&CLEANED, true), 0, "the hook of the lifecycle");
        assert_eq!(counted(&CLEANED, false), 1, "the hook of the lifecycle");
    }
}
