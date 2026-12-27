//! `is_parsing`, as the panic hook of a program asks it. The hook is the
//! process's, so this file has one test.

use std::panic;
use std::sync::Mutex;
use std::thread;

use pathlamp_markdown::{is_parsing, panic_on, parse};
use pathlamp_text::TextStore;

/// What each panic was asked in the hook: whether its thread was parsing,
/// and whether another was said to be.
static ASKED: Mutex<Vec<(bool, bool)>> = Mutex::new(Vec::new());

fn asked() -> Vec<(bool, bool)> {
    std::mem::take(&mut *ASKED.lock().unwrap())
}

#[test]
fn a_thread_is_parsing_during_a_panic_of_the_parser_and_at_no_other_time() {
    panic_on("mark-told");
    panic::set_hook(Box::new(|_| {
        let elsewhere = thread::spawn(is_parsing).join().unwrap();
        ASKED.lock().unwrap().push((is_parsing(), elsewhere));
    }));
    let bad = || parse("a.md", TextStore::from_bytes(b"# mark-told\n"));

    assert!(!is_parsing());
    parse("a.md", TextStore::from_bytes(b"# fine\n"));
    assert!(!is_parsing(), "after a text that is parsed");

    for round in 0..2 {
        assert!(bad().parse_failed, "round {round}");
        assert_eq!(asked(), [(true, false)], "round {round}");
        assert!(!is_parsing(), "after a panic that is caught");

        // A panic of the program itself, right after.
        assert!(panic::catch_unwind(|| panic!("the program's own")).is_err());
        assert_eq!(asked(), [(false, false)], "round {round}");
    }

    let worker = thread::spawn(move || (bad().parse_failed, is_parsing()));
    assert_eq!(worker.join().unwrap(), (true, false));
    assert_eq!(asked(), [(true, false)]);
}
