//! `is_drawing`, as the panic hook of a program asks it (markdown 6,
//! formula-bitmaps). The hook is the process's, so this file has one test.

#![cfg(feature = "pictures")]

mod bitmap_common;

use std::panic;
use std::sync::Mutex;
use std::thread;

use bitmap_common::{INK, look};
use pathlamp_draw::{FormulaSvg, NotDrawn, formula_bitmap, formula_svg, is_drawing, panic_on};

/// What each panic was asked in the hook: whether its thread was drawing, and
/// whether another was said to be.
static ASKED: Mutex<Vec<(bool, bool)>> = Mutex::new(Vec::new());

fn asked() -> Vec<(bool, bool)> {
    std::mem::take(&mut *ASKED.lock().unwrap())
}

/// What a way to draw that panics gave, what its panic was asked, and whether
/// the thread was drawing after it.
type Seen = (Option<NotDrawn>, Vec<(bool, bool)>, bool);

#[test]
fn a_thread_is_drawing_during_a_panic_of_a_library_and_at_no_other_time() {
    panic_on("drawing told");
    let bitmap = |set: &FormulaSvg| formula_bitmap(set, look((9, 17), INK), 80).err();
    // One for each library, that which sets a formula and that which paints it.
    let set = || formula_svg("x % drawing told", true).err();
    let painted = || {
        let mut set = formula_svg("x", true).unwrap();
        set.svg = set.svg.replace("<defs>", "<defs><!-- drawing told -->");
        bitmap(&set)
    };
    let ways: [(&str, &(dyn Fn() -> Option<NotDrawn> + Sync)); 2] =
        [("set", &set), ("painted", &painted)];

    assert!(!is_drawing());
    let fine = formula_svg("x + y", true).unwrap();
    assert!(!is_drawing(), "after a formula that is set");
    assert_eq!(bitmap(&fine), None);
    assert!(!is_drawing(), "after a bitmap that is made");

    // Nothing is asserted while this hook is there: it prints no message.
    let printing = panic::take_hook();
    panic::set_hook(Box::new(|_| {
        let elsewhere = thread::spawn(is_drawing).join().unwrap();
        ASKED.lock().unwrap().push((is_drawing(), elsewhere));
    }));
    let mut seen: Vec<(String, Seen)> = Vec::new();
    let mut own = Vec::new();
    for (name, way) in ways {
        for round in 0..2 {
            let given = way();
            seen.push((format!("{name} {round}"), (given, asked(), is_drawing())));
            // A panic of the program itself, right after.
            let _ = panic::catch_unwind(|| panic!("the program's own"));
            own.push(asked());
        }
        let there = thread::scope(|scope| scope.spawn(|| (way(), is_drawing())).join());
        let (given, after) = there.unwrap_or_default();
        seen.push((format!("{name} on a thread"), (given, asked(), after)));
    }
    panic::set_hook(printing);

    for (name, seen) in seen {
        let right = (Some(NotDrawn::Invalid), vec![(true, false)], false);
        assert_eq!(seen, right, "{name}");
    }
    assert_eq!(own, vec![vec![(false, false)]; 4]);
}
