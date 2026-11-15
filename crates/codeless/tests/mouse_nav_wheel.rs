//! Wheel ticks written to the terminal, on a file longer than the
//! screen: each is one `j` or `k`, which scrolls a line there. The top
//! line moves by one, and the cursor rides along once the first tick
//! has brought it inside the scroll margin: from line 1 to line 4, as
//! `j` takes it. (`mouse_nav.rs` expects the cursor a line on, which is
//! what `j` does only where nothing can scroll.)

mod mouse_nav_common;

use mouse_nav_common::*;

fn view_of(scratch: &Scratch, session: &str) -> (u64, u64) {
    let info = scratch.ctl_result(session, &["view.info"]);
    (
        info["top"].as_u64().unwrap(),
        info["cursor"].as_u64().unwrap(),
    )
}

#[test]
fn wheel_ticks_written_to_the_terminal_scroll_a_line_each_as_j_and_k_do() {
    let scratch = Scratch::new();
    let wheeled = scratch.view("w1", "long.txt");
    let keyed = scratch.view("w2", "long.txt");
    assert_eq!(view_of(&scratch, "w1"), (0, 1));

    // The first two ticks walk the cursor to the scroll margin.
    for _ in 0..2 {
        wheel(&wheeled, true, 10, 10);
        keyed.send_keys("j").unwrap();
    }
    scratch.until(|| view_of(&scratch, "w1") == (0, 3));
    scratch.until(|| view_of(&scratch, "w2") == (0, 3));

    wheel(&wheeled, true, 10, 10);
    scratch.until(|| view_of(&scratch, "w1").0 == 1);
    keyed.send_keys("j").unwrap();
    scratch.until(|| view_of(&scratch, "w2").0 == 1);
    assert_eq!(view_of(&scratch, "w1"), (1, 4));
    assert_eq!(view_of(&scratch, "w1"), view_of(&scratch, "w2"));

    for _ in 0..2 {
        wheel(&wheeled, true, 10, 10);
        keyed.send_keys("j").unwrap();
    }
    scratch.until(|| view_of(&scratch, "w1").0 == 3);
    scratch.until(|| view_of(&scratch, "w2").0 == 3);
    assert_eq!(view_of(&scratch, "w1"), (3, 6));
    assert_eq!(view_of(&scratch, "w1"), view_of(&scratch, "w2"));

    wheel(&wheeled, false, 10, 10);
    keyed.send_keys("k").unwrap();
    scratch.until(|| view_of(&scratch, "w1").0 == 2);
    scratch.until(|| view_of(&scratch, "w2").0 == 2);
    assert_eq!(view_of(&scratch, "w1"), (2, 5));
    assert_eq!(view_of(&scratch, "w1"), view_of(&scratch, "w2"));
    quit(&wheeled);
    quit(&keyed);
}
