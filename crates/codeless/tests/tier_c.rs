//! Tier C, old terminals (`TERM=vt100`, `linux`, `dumb`): the real
//! binary in a PTY, with the criteria on the raw bytes it writes, since
//! no hardware is at hand. Under the console class codeless writes no
//! mode, colour or OSC sequence the terminal is not known to take.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Size};

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A directory of this suite's own under the target directory.
fn dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("tier-c")
        .join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A `README.md` with a heading, a link, a code block, a table and a
/// rule, then sixty short paragraphs, `row-001` to `row-060`.
fn readme() -> PathBuf {
    let path = dir("readme").join("README.md");
    let mut text = String::from(
        "# Title\n\nSee [the page](https://example.com/page).\n\n\
         ```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n---\n\n",
    );
    for n in 1..=60 {
        text.push_str(&format!("row-{n:03}\n\n"));
    }
    fs::write(&path, text).unwrap();
    path
}

/// Options for `term`, with no `COLORTERM`; `--no-query` is the
/// script's to give or not.
fn options(term: &str) -> Options {
    Options {
        term: term.into(),
        colorterm: String::new(),
        no_query: false,
    }
}

/// `codeless ARGS FILE` under `sh -c` on a terminal `term`, once `wait`
/// text is on the screen.
fn viewing(term: &str, args: &str, file: &Path, wait: &str) -> Harness {
    let script = format!(
        "exec '{}' {args} '{}'",
        codeless().display(),
        file.display()
    );
    let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options(term)).unwrap();
    harness.wait_for(|s| s.contains(wait), TIMEOUT).unwrap();
    harness
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// The parameters of the last SGR sequence written before the first
/// `text` that follows one.
fn sgr_before(bytes: &str, text: &str) -> String {
    let at = bytes.find(text).unwrap_or_else(|| panic!("{text:?} in {bytes:?}"));
    let before = &bytes[..at];
    let start = before.rfind("\x1b[").expect("an SGR before the text");
    let sequence = &before[start + 2..];
    sequence
        .strip_suffix('m')
        .unwrap_or_else(|| panic!("{sequence:?} is not an SGR sequence"))
        .to_owned()
}

/// Whether an SGR parameter sets a foreground colour of 16 colours.
fn is_16_colour(parameter: &str) -> bool {
    parameter
        .parse::<u8>()
        .is_ok_and(|n| (30..=37).contains(&n) || (90..=97).contains(&n))
}

// The Linux console: named colours as `30`-`37` / `90`-`97`.

#[test]
fn the_linux_console_gets_the_heading_colour_as_a_16_colour_parameter_as_render_writes_it() {
    let file = readme();
    let harness = viewing("linux", "", &file, "Title");
    quit(&harness);
    let bytes = written(&harness);
    assert!(!bytes.contains("38;5;"), "{bytes:?}");
    assert!(!bytes.contains("38;2;"), "{bytes:?}");
    let screen = sgr_before(&bytes, "Title");
    assert!(
        screen.split(';').any(is_16_colour),
        "the heading's SGR {screen:?}"
    );

    let home = dir("render-home");
    let output: Output = Command::new(codeless())
        .args(["render", "--color=16"])
        .arg(&file)
        .env_clear()
        .env("TERM", "linux")
        .env("LANG", "C.UTF-8")
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let rendered = String::from_utf8(output.stdout).unwrap();
    assert_eq!(sgr_before(&rendered, "Title"), screen, "{rendered:?}");
}
