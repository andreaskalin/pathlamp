//! Many short rows deep within quotes and lists take little more memory than
//! the rows of an ordinary file of the same size (release 5,
//! rows-share-their-prefixes). 100 kB of such rows took hundreds of megabytes,
//! as every row held a run and a unit for each block around it.
//!
//! What is counted are the bytes allocated and not yet freed while the file is
//! laid out, on all threads, by an allocator of this test, so the numbers are
//! the same however loaded the machine is.

mod common;

use common::doc;
use pathlamp_layout::{Glyphs, LayoutOptions, layout};
use pathlamp_model::Document;
use std::alloc::{GlobalAlloc, Layout as AllocLayout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Mutex, PoisonError};

struct Counting;

static IN_USE: AtomicIsize = AtomicIsize::new(0);
static PEAK: AtomicIsize = AtomicIsize::new(0);

fn count(bytes: isize) {
    let used = IN_USE.fetch_add(bytes, Ordering::Relaxed) + bytes;
    PEAK.fetch_max(used, Ordering::Relaxed);
}

// SAFETY: every call is passed to `System` unchanged; the counters are
// atomics, which neither allocate nor panic.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: AllocLayout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: AllocLayout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Held by every test, so that each counts only its own.
static COUNTING: Mutex<()> = Mutex::new(());

/// The size of the files, in bytes, or a few less.
const FILE: usize = 100_000;

/// How much more than an ordinary file one may take.
const MORE: isize = 100_000_000;

const WIDTHS: [usize; 3] = [20, 80, 200];

/// `head`, then `unit` over and over, [`FILE`] bytes or a few less in all.
fn filled(head: &str, unit: &str) -> String {
    let mut text = head.to_owned() + &unit.repeat((FILE - head.len()) / unit.len());
    text.push_str("\n\nlast.\n");
    text
}

/// Paragraphs of some lines of words.
fn ordinary() -> String {
    let line = "some words of an ordinary text in a file\n";
    filled("", &format!("{}\n", line.repeat(4)))
}

/// A list of `levels` levels by two columns, each item begun by `mark`, its
/// lines behind `before`.
fn list(levels: usize, before: &str, mark: &str) -> String {
    (0..levels)
        .map(|i| format!("{before}{}{mark}a\n", "  ".repeat(i)))
        .collect()
}

/// 16 quotes and 16 items, one in another in turns: no two neighbours are of
/// a kind.
fn in_turns() -> String {
    let mut text = String::new();
    let mut open = 0;
    for more in [8, 4, 2, 1, 1] {
        text += &format!("{}{}a\n", ">   ".repeat(open), "> - ".repeat(more));
        open += more;
    }
    text
}

/// What the layout of `doc` takes at `width` at the most, and its rows.
fn peak(doc: &Document, width: usize) -> (isize, usize) {
    let before = IN_USE.load(Ordering::Relaxed);
    PEAK.store(before, Ordering::Relaxed);
    let laid = layout(doc, width, &LayoutOptions::default(), Glyphs::Unicode);
    let peak = PEAK.load(Ordering::Relaxed) - before;
    (peak, laid.lines.len())
}

/// Each of `cases`, a name and a text, takes at most [`MORE`] more than `base`
/// at every width.
#[track_caller]
fn assert_little_more(base: &str, cases: &[(&str, String)]) {
    let _counting = COUNTING.lock().unwrap_or_else(PoisonError::into_inner);
    let base = doc(base);
    let cases: Vec<_> = cases.iter().map(|(name, text)| (name, doc(text))).collect();
    let mut over = Vec::new();
    for width in WIDTHS {
        let (least, _) = peak(&base, width);
        for (name, doc) in &cases {
            let (most, rows) = peak(doc, width);
            let said = format!(
                "{name} at {width}: {} kB in {rows} rows, beside {} kB",
                most / 1000,
                least / 1000
            );
            println!("{said}");
            assert!(rows > 10_000, "the premise, many rows: {said}");
            if most > least + MORE {
                over.push(said);
            }
        }
    }
    assert!(over.is_empty(), "more than {MORE} bytes more: {over:#?}");
}

/// Rows of their own words, so that no two rows are alike.
fn numbered(head: &str) -> String {
    let mut text = head.to_owned();
    for i in 0.. {
        if text.len() > FILE - 16 {
            break;
        }
        text += &format!("{i:x}\\\n");
    }
    text + "\n\nlast.\n"
}

#[test]
fn short_rows_in_deep_quotes_and_lists() {
    let footnote = format!("x[^1]\n\n[^1]: t\n\n{}", list(46, "    ", "- "));
    assert_little_more(
        &ordinary(),
        &[
            ("48 levels of a list", filled(&list(48, "", "- "), "b\\\n")),
            (
                "16 quotes",
                filled(&format!("{}a\\\n", "> ".repeat(16)), "b\\\n"),
            ),
            (
                "a list in 16 quotes",
                filled(&list(32, &"> ".repeat(16), "- "), "b\\\n"),
            ),
            ("quotes and items in turns", filled(&in_turns(), "b\\\n")),
            ("tasks", filled(&list(48, "", "- [ ] "), "b\\\n")),
            ("a list after a footnote", filled(&footnote, "b\\\n")),
            ("rows of their own", numbered(&list(48, "", "- "))),
            (
                "rows without text",
                filled(&format!("{}b\\\n", list(48, "", "- ")), "\\\n"),
            ),
        ],
    );
}

/// A fence or a comment of blank lines in the deepest item: a row for each
/// byte. Outside a list it takes more than an ordinary file already, so that
/// is what it is compared with.
#[track_caller]
fn assert_little_more_than_outside_a_list(open: &str, close: &str) {
    let within = |head: &str, indent: &str| {
        let head = format!("{head}{indent}{open}\n");
        let tail = format!("{indent}{close}");
        let blank = "\n".repeat(FILE - head.len() - tail.len());
        format!("{head}{blank}{tail}\n\nlast.\n")
    };
    let flat = within("", "");
    let deep = within(&(list(48, "", "- ") + "\n"), &" ".repeat(96));
    assert_little_more(&flat, &[(open, deep)]);
}

#[test]
fn blank_lines_of_a_fence_in_a_deep_list() {
    assert_little_more_than_outside_a_list("```", "```");
}

#[test]
fn blank_lines_of_a_comment_in_a_deep_list() {
    assert_little_more_than_outside_a_list("<!--", "-->");
}
