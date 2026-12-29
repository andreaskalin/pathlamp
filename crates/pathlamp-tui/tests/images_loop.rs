//! The viewer's loop with a photograph of twelve megapixels in the document
//! (markdown 6, images-in-the-terminal, criterion 5): while it is read, decoded
//! and sent every key is answered in the next frame. Nothing here measures a
//! time: the decoding is held at a door, what is sent is counted in bytes, the
//! clock of the client is moved by the test, and that the bytes of the picture
//! are not copied by the loop's thread is seen by what that thread allocates.
#![cfg(feature = "pictures")]

#[path = "pictures/common.rs"]
mod common;
mod draw_common;
mod image_common;
mod mouse_select_common;
#[path = "../../../test-support/picture_terminal/mod.rs"]
mod terminal;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Duration;

use common::Reader;
use draw_common::{mouse_common, *};
use image_common::*;
use pathlamp_core::ImageStep;
use pathlamp_tui::EventLoop;
use pathlamp_tui::Viewing;
use pathlamp_tui::view::render_screen;
use serde_json::json;

/// A global allocator that counts, per thread, the bytes allocated.
struct Counting;

thread_local! {
    static ALLOCATED: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: every call is passed to `System` unchanged; the counter is a
// const-initialised thread local without a destructor, which neither
// allocates nor panics (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCATED.try_with(|bytes| bytes.set(bytes.get() + layout.size()));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The bytes that `work` allocates on this thread.
fn allocated(work: impl FnOnce()) -> usize {
    let before = ALLOCATED.with(Cell::get);
    work();
    ALLOCATED.with(Cell::get) - before
}

/// The screen that the model of a terminal has.
const SCREEN: (u16, u16) = (80, 24);

/// The most that a turn writes, its frame and some of a picture: of that it
/// sends 64 kB.
const MOST_SENT: usize = 80_000;

/// 4000 by 3000 pixels in patches of colours like noise, each larger than a
/// pixel of what is shown, so that its bitmap can be made no smaller.
fn photograph() -> Vec<u8> {
    png(4000, 3000, |x, y| {
        let patch = (x / 12).wrapping_mul(0x9e37_79b9) ^ (y / 12).wrapping_mul(0x85eb_ca6b);
        let noise = (patch ^ (patch >> 15)).wrapping_mul(0x2c1b_3c6d);
        let noise = noise ^ (noise >> 12);
        [noise as u8, (noise >> 8) as u8, (noise >> 16) as u8]
    })
}

/// Presses `j` and `k` by turns, and checks that each is answered in the one
/// frame that the turn after it draws; what the loop's thread allocated.
struct Keys(usize);

impl Keys {
    #[track_caller]
    fn press(&mut self, view: &mut EventLoop) -> usize {
        let name = ["j", "k"][self.0 % 2];
        self.0 += 1;
        let (before, frames) = (rows_now(view), view.front_end().redraw_count());
        let allocated = allocated(|| key(view, name));
        assert_eq!(view.front_end().redraw_count(), frames + 1, "{name}");
        assert_ne!(rows_now(view), before, "{name} is not answered");
        let drawn = view.front_end().redraws().last().unwrap();
        assert!(!drawn.lines.is_empty(), "{name} is not shown");
        allocated
    }
}

/// The bytes of the only picture on the screen.
fn picture(view: &mut EventLoop) -> Option<usize> {
    let view = view.view_mut();
    let screen = render_screen(view, view.size().unwrap());
    let pictures = screen.pictures();
    assert!(pictures.len() <= 1);
    pictures.first().map(|shown| shown.picture.png().len())
}

#[test]
fn every_key_is_answered_in_the_next_frame_while_a_photograph_is_decoded_and_sent() {
    let door = Door::default();
    door.hold("photo.png", ImageStep::Size);
    door.hold("photo.png", ImageStep::Picture);
    let lines: String = (0..60).map(|n| format!("\nline {n}\n")).collect();
    let text = format!("top\n\n![a](photo.png)\n{lines}");
    let mut v = viewer_of(&text, &[("photo.png", photograph())], SCREEN, &door);
    let view = &mut v.view;
    let mut terminal = Reader::new();
    let mut keys = Keys(0);
    // The size is looked for.
    door.wait_for("photo.png", ImageStep::Size);
    for _ in 0..5 {
        keys.press(view);
    }
    assert_eq!(rows(view)[2], "[image: a]");
    door.let_go("photo.png", ImageStep::Size);
    turn_until(view, "the room", |view| rows(view)[2].is_empty());
    // It is decoded.
    door.wait_for("photo.png", ImageStep::Picture);
    let usual = (0..10).map(|_| keys.press(view)).max().unwrap();
    assert_eq!(picture(view), None);
    door.let_all_go();
    let mut turns = 0;
    let (bytes, most) = loop {
        terminal.read(view.front_end());
        let allocated = keys.press(view);
        if let Some(bytes) = picture(view) {
            break (bytes, allocated);
        }
        turns += 1;
        assert!(turns < 60_000, "it never comes");
        std::thread::sleep(Duration::from_millis(1));
    };
    // The premise: the picture is far more than one turn sends.
    assert!(bytes > 400_000, "{bytes} bytes");
    // What a turn sends is allocated some times over, half a megabyte; a copy
    // of the picture beside that is over this.
    let limit = usual + bytes + bytes / 2;
    assert!(
        most < limit,
        "{most} bytes allocated in the turn that got a picture of {bytes}, {usual} in others"
    );
    // It is sent, some of it after the frame of each key.
    let clock = view.front_end().virtual_clock();
    let mut under_way = 0;
    let mut turns = 0;
    while terminal.terminal.shown().is_empty() {
        let read = terminal.read(view.front_end());
        assert!(read <= MOST_SENT, "{read} bytes in a turn");
        under_way += usize::from(terminal.terminal.is_in_a_transfer());
        clock.advance(Duration::from_millis(200));
        let allocated = keys.press(view);
        assert!(
            allocated < limit,
            "{allocated} bytes allocated to send some of {bytes}, {usual} in other turns"
        );
        turns += 1;
        assert!(turns < 1000, "never all of {bytes} bytes");
    }
    assert!(
        under_way >= 3,
        "a key came {under_way} times while it was sent"
    );
}
