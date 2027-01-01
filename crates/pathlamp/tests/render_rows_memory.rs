//! What `pathlamp render` of many short rows deep within quotes and lists takes
//! in memory, as a black box: less than 100 MB more than of an ordinary file of
//! the same size (release 5, rows-share-their-prefixes). 100 kB took up to 400
//! MB, and a fence of blank lines in a deep list a gigabyte. What the layout
//! holds is counted in `crates/pathlamp-layout/tests/rows_prefix_memory.rs`.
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

const WIDTHS: [usize; 3] = [20, 80, 200];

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
            .prefix("pathlamp-render-rows-")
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

/// Each of `cases`, a name and a text, takes at most [`MORE`] more than `base`
/// at every width, and its last word is printed.
#[track_caller]
fn assert_little_more(base: &str, cases: &[(&str, String)]) {
    let files = Files::new();
    let base = files.write("base.md", base);
    let mut over = Vec::new();
    for width in WIDTHS {
        let least = render(&base, width).expect("the file without depth is rendered");
        for (i, (name, text)) in cases.iter().enumerate() {
            assert!(text.len() <= FILE + 100, "{} bytes", text.len());
            let file = files.write(&format!("{i}.md"), text);
            match render(&file, width) {
                Ok(most) => {
                    let said = format!("{name} at {width}: {most} KiB, beside {least}");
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
