//! An image whose file answers after the reader was left behind with it is shown
//! then, without a key. That reader is no job any more, so `settle` does not
//! wait for it.

use std::sync::mpsc;
use std::thread;

use pathlamp_core::ImageStep::{Picture, Size};
use pathlamp_tui::Event;
use serde_json::json;

use crate::draw_common::*;
use crate::image_common::*;

#[test]
fn what_a_reader_left_behind_reads_in_the_end_comes_by_itself() {
    let door = Door::default();
    door.hold("green.png", Size);
    door.hold("blue.png", Picture);
    let names = ["green.png", "blue.png", "red.png"];
    let files = names.map(|name| (name, image(name, (60, 40))));
    let text = "![a](green.png)\n\n![b](blue.png)\n\n![c](red.png)\n";
    let mut v = viewer_of(text, &files, (60, 24), &door);
    let view = &mut v.view;
    turn_until(view, "the text of those that hang", |view| {
        rows(view)[..3] == ["[image: a]", "", "[image: b]"] && files_on(view) == ["red.png"]
    });
    settle(view);
    // From here on only the viewer itself has the loop turn; one that nothing
    // wakes is woken in the end, to fail.
    let (done, wait) = mpsc::channel::<()>();
    let sender = view.sender();
    let watch = thread::spawn(move || {
        let is_late = wait.recv_timeout(TIMEOUT) == Err(mpsc::RecvTimeoutError::Timeout);
        if is_late {
            let _ = sender.send(Event::Command {
                method: "job.list".into(),
                params: json!({}),
                reply: None,
            });
        }
        is_late
    });
    door.let_all_go();
    while files_on(view) != names && !watch.is_finished() {
        view.turn().unwrap();
    }
    drop(done);
    assert!(
        !watch.join().unwrap(),
        "it did not come: {:?}",
        files_on(view)
    );
}
