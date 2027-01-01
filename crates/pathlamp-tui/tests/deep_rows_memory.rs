//! A file of 100 kB of short rows deep within quotes and lists takes the
//! viewer less than 100 MB more than an ordinary file of that size (release 5,
//! rows-share-their-prefixes).
//!
//! What is counted are the bytes allocated and not yet freed, on all threads,
//! from before the file is opened until it is parsed and drawn, so the numbers
//! are the same however loaded the machine is. This is the only test of the
//! program.

#[path = "../../../test-support/whole_file.rs"]
mod whole_file;

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};
use whole_file::read_whole;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Counting;

// SAFETY: every call goes to the system allocator as it came; the
// counting beside it touches no allocated memory.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let now = LIVE.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        // SAFETY: as the caller of this function promises.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: as the caller of this function promises.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const FILE: usize = 100_000;

const MORE: usize = 100_000_000;

const HEIGHT: u16 = 40;

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

/// The most allocated while a viewer of `width` columns opens `path`, parses
/// it and draws it, over what was allocated before.
fn peak_of_viewing(path: &Path, width: u16) -> usize {
    let before = LIVE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let mut session = Session::with_extensions(&[pathlamp_tui::register]);
    session.set_cache_dir(None);
    let size = Size {
        width,
        height: HEIGHT,
    };
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    read_whole(&mut view);
    view.draw().unwrap();
    PEAK.load(Ordering::Relaxed) - before
}

/// `head`, then `unit` over and over, [`FILE`] bytes or a few less in all.
fn filled(head: &str, unit: &str) -> String {
    let mut text = head.to_owned() + &unit.repeat((FILE - head.len()) / unit.len());
    text.push_str("\n\nlast.\n");
    text
}

/// A list of `levels` levels by two columns, each item begun by `mark`, its
/// lines behind `before`.
fn list(levels: usize, before: &str, mark: &str) -> String {
    (0..levels)
        .map(|i| format!("{before}{}{mark}a\n", "  ".repeat(i)))
        .collect()
}

/// 16 quotes and 16 items, one in another in turns.
fn in_turns() -> String {
    let mut text = String::new();
    let mut open = 0;
    for more in [8, 4, 2, 1, 1] {
        text += &format!("{}{}a\n", ">   ".repeat(open), "> - ".repeat(more));
        open += more;
    }
    text
}

#[test]
fn short_rows_in_deep_quotes_and_lists_take_the_viewer_little_more_than_words() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-deep-rows-")
        .tempdir()
        .unwrap();
    let footnote = format!("x[^1]\n\n[^1]: t\n\n{}", list(46, "    ", "- "));
    let cases = [
        ("list", filled(&list(48, "", "- "), "b\\\n")),
        (
            "quotes",
            filled(&format!("{}a\\\n", "> ".repeat(16)), "b\\\n"),
        ),
        ("mixed", filled(&in_turns(), "b\\\n")),
        ("tasks", filled(&list(48, "", "- [ ] "), "b\\\n")),
        ("footnote", filled(&footnote, "b\\\n")),
    ];
    let line = "some words of an ordinary text in a file\n";
    let ordinary = tmp.path().join("ordinary.md");
    std::fs::write(&ordinary, filled("", &format!("{}\n", line.repeat(4)))).unwrap();
    let mut over = Vec::new();
    for width in [20, 80, 200] {
        let least = peak_of_viewing(&ordinary, width);
        for (name, text) in &cases {
            let path = tmp.path().join(format!("{name}.md"));
            std::fs::write(&path, text).unwrap();
            let most = peak_of_viewing(&path, width);
            let said = format!(
                "{name} at {width}: {} kB, beside {} kB",
                most / 1000,
                least / 1000
            );
            println!("{said}");
            if most > least + MORE {
                over.push(said);
            }
        }
    }
    assert!(over.is_empty(), "more than {MORE} bytes more: {over:#?}");
}
