//! What `pathlamp render` of files with very many marks on a line takes in
//! memory, as a black box: little more than of an ordinary file of the same
//! size, whatever the width (the limits are in
//! `crates/pathlamp-markdown/tests/nesting_limit.rs`). 100 kB of `> - ` took a
//! gigabyte.
//!
//! What counts is the most memory the process had, as the system says when it
//! ends. The process has a limit of its own, so that a program that takes too
//! much ends instead of taking all there is; one runs at a time.
//!
//! Linux only: elsewhere is no such limit, and the parts are the same.

#![cfg(target_os = "linux")]

mod common;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};

/// The address space of a process, in KiB.
const LIMIT: usize = 700_000;

/// The size of the files, in bytes, or a few less.
const FILE: usize = 100_000;

/// How much more than an ordinary file one may take, in KiB.
const MORE: usize = 100_000;

const WIDTHS: [usize; 3] = [20, 30, 80];

/// Held while a process runs.
static RUNNING: Mutex<()> = Mutex::new(());

/// Renders `file` at `width` and gives the most memory it had, in KiB, or what
/// it said if it failed; what it prints goes to a file beside `file`.
// `wait4` waits for the child: it alone says what memory a child had.
#[allow(clippy::zombie_processes)]
fn render(file: &Path, width: usize) -> Result<usize, String> {
    let _running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    let (out, err) = (file.with_extension("out"), file.with_extension("err"));
    let child = common::command("/bin/sh")
        .arg("-c")
        .arg(format!("ulimit -c 0 && ulimit -v {LIMIT} && exec \"$@\""))
        .args(["sh", env!("CARGO_BIN_EXE_pathlamp"), "render", "--no-query"])
        .args(["--color", "never", "--width", &width.to_string()])
        .arg(file)
        .env("LANG", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(File::create(&out).unwrap())
        .stderr(File::create(&err).unwrap())
        .spawn()
        .unwrap();
    let pid = libc::pid_t::try_from(child.id()).unwrap();
    let mut status = 0;
    // SAFETY: all zeros is a `rusage`, and both pointers are to values that
    // outlive the call. The child is this test's own, and nothing else waits
    // for it: a dropped `Child` does not.
    let (waited, usage) = unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        (libc::wait4(pid, &mut status, 0, &mut usage), usage)
    };
    assert_eq!(waited, pid, "{}", std::io::Error::last_os_error());
    if status != 0 {
        let said = std::fs::read_to_string(&err).unwrap();
        return Err(format!("ended with {status:#x}, {}", said.trim()));
    }
    Ok(usize::try_from(usage.ru_maxrss).unwrap())
}

struct Files {
    dir: tempfile::TempDir,
}

impl Files {
    fn new() -> Files {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-render-nesting-")
            .tempdir()
            .unwrap();
        Files { dir }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

/// `unit` over and over, `bytes` or a few less.
fn filled(unit: &str, bytes: usize) -> String {
    unit.repeat(bytes / unit.len())
}

/// Paragraphs of some lines of words.
fn ordinary(bytes: usize) -> String {
    let line = "some words of an ordinary text in a file\n";
    filled(&format!("{}\n", line.repeat(4)), bytes)
}

/// Each of `cases`, a name and a text, takes at most [`MORE`] more than an
/// ordinary file, and its last word is printed.
#[track_caller]
fn assert_little_more(cases: &[(&str, String)]) {
    let files = Files::new();
    let mut over = Vec::new();
    for width in WIDTHS {
        let plain = files.write("ordinary.md", &ordinary(FILE));
        let least = render(&plain, width).expect("an ordinary file is rendered");
        for (i, (name, text)) in cases.iter().enumerate() {
            assert!(text.len() <= FILE + 100, "{} bytes", text.len());
            let file = files.write(&format!("{i}.md"), &format!("{text}\n\nlast.\n"));
            match render(&file, width) {
                Ok(most) => {
                    let said = format!("{name} at {width}: {most} KiB, an ordinary file {least}");
                    println!("{said}");
                    if most > least + MORE {
                        over.push(said);
                    }
                    let shown = std::fs::read_to_string(file.with_extension("out")).unwrap();
                    assert!(shown.contains("last."), "{name}: the end is not shown");
                }
                Err(said) => over.push(format!("{name} at {width}: {said}")),
            }
        }
    }
    assert!(over.is_empty(), "more than {MORE} KiB more: {over:#?}");
}

#[test]
fn a_line_of_very_many_marks() {
    let line = |unit| filled(unit, FILE) + "a";
    assert_little_more(&[
        ("quotes and items", line("> - ")),
        ("items", line("- ")),
        ("numbers", line("1. ")),
        ("three kinds", line(">- 1. ")),
        ("quotes", line(">")),
    ]);
}

/// Every line has as many marks as open blocks, or one more, and two words. With
/// a single letter instead, 3 000 lines of 16 items are 96 000 blocks, which take
/// some 110 MB more; that is a line within the limits, and what it took before.
#[test]
fn short_lines_at_the_limit_and_past_it() {
    let lines = |marks: String, end: &str| filled(&format!("{marks}some words{end}"), FILE);
    assert_little_more(&[
        ("16 quotes", lines("> ".repeat(16), "\n\n")),
        ("17 quotes", lines("> ".repeat(17), "\n\n")),
        ("16 quotes without blanks", lines(">".repeat(16), "\n\n")),
        ("16 items", lines("- ".repeat(16), "\n")),
        ("17 items", lines("- ".repeat(17), "\n")),
        ("17 quotes and items", lines("> - ".repeat(8) + ">", "\n")),
    ]);
}

/// Lists that go in by their indent, to the last level and past it.
#[test]
fn short_lines_of_a_list_at_the_limit_of_levels_and_past_it() {
    let list = |levels: usize, indent: &str| -> String {
        (0..levels)
            .map(|i| format!("{}- a\n", indent.repeat(i)))
            .collect()
    };
    let deep = |marks: &str| {
        let lines = format!("\n{}{marks}a\n", " ".repeat(66));
        let list = list(17, "    ");
        list.clone() + &filled(&lines, FILE - list.len())
    };
    assert_little_more(&[
        ("24 levels", filled(&list(24, "    "), FILE)),
        ("40 levels", filled(&list(40, "    "), FILE)),
        ("24 levels by tabs", filled(&list(24, "\t"), FILE)),
        ("48 levels by two", filled(&list(48, "  "), FILE)),
        ("48 levels on each line", deep(&"> ".repeat(15))),
        ("49 levels on each line", deep(&"> ".repeat(16))),
        ("48 levels of items", deep(&"- ".repeat(15))),
    ]);
}

/// Four times the text takes no more than twice four times what it takes beside
/// an ordinary file, or beside 16 MiB, whichever is more.
#[test]
fn the_memory_grows_with_the_text() {
    let files = Files::new();
    for unit in ["> - ", "- "] {
        let more = |bytes: usize| {
            let text = filled(unit, bytes) + "a\n";
            let plain = files.write("ordinary.md", &ordinary(bytes));
            let file = files.write("deep.md", &text);
            let least = render(&plain, 30).expect("an ordinary file is rendered");
            let most = render(&file, 30).unwrap_or_else(|said| panic!("{unit:?}: {said}"));
            most.saturating_sub(least)
        };
        let (short, long) = (more(FILE / 2), more(2 * FILE));
        let said = format!("{unit:?}: {short} KiB more, and {long} for four times the text");
        println!("{said}");
        assert!(long <= 8 * short.max(16 << 10), "{said}");
    }
}
