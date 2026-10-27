//! Tier C, old terminals (`TERM=vt100`, `linux`, `dumb`): the real
//! binary in a PTY, with the criteria on the raw bytes it writes, since
//! no hardware is at hand. Under the console class codeless writes no
//! mode, colour or OSC sequence the terminal is not known to take.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use codeless_ptytest::{Harness, Options, Size};
use serde_json::Value;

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

/// The parameters of the SGR sequence just before `prefix`, where
/// `text` follows `prefix` with nothing but SGR sequences between (the
/// screen writes `# Title` as one run, the renderer `# ` and `Title` as
/// two runs of one style).
fn sgr_before(bytes: &str, prefix: &str, text: &str) -> String {
    bytes
        .match_indices(prefix)
        .find_map(|(at, _)| {
            let parameters = trailing_sgr(&bytes[..at])?;
            let mut rest = &bytes[at + prefix.len()..];
            while let Some(after) = leading_sgr(rest) {
                rest = after;
            }
            rest.starts_with(text).then(|| parameters.to_owned())
        })
        .unwrap_or_else(|| panic!("no SGR before {prefix:?}{text:?} in {bytes:?}"))
}

/// The parameters of the SGR sequence `before` ends with.
fn trailing_sgr(before: &str) -> Option<&str> {
    let start = before.rfind("\x1b[")?;
    let parameters = before[start + 2..].strip_suffix('m')?;
    parameters
        .chars()
        .all(|c| c.is_ascii_digit() || c == ';' || c == ':')
        .then_some(parameters)
}

/// `text` after the SGR sequence it starts with.
fn leading_sgr(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("\x1b[")?;
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == ';' || c == ':'))?;
    rest[end..].strip_prefix('m')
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
    let screen = sgr_before(&bytes, "# ", "Title");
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
    assert_eq!(sgr_before(&rendered, "# ", "Title"), screen, "{rendered:?}");
}

// No clipboard and no hyperlinks: the console class and `dumb` say no
// to OSC 52 and OSC 8 from the environment.

#[test]
fn term_caps_says_no_osc_52_and_no_osc_8_from_the_environment() {
    for term in ["vt100", "linux", "dumb"] {
        let output = Command::new(codeless())
            .arg("caps")
            .env_clear()
            .env("TERM", term)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let text = String::from_utf8(output.stdout).unwrap();
        for line in ["osc52: false (env)", "osc8: false (env)"] {
            assert!(text.lines().any(|l| l == line), "{term}: {text}");
        }
    }
}

/// A runtime directory for the session's socket and a `PATH` directory
/// holding a fake `xclip`, which records its standard input.
struct Scratch {
    root: PathBuf,
    bin: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("cl-tier-c-{}-{name}", std::process::id()));
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let stdin = root.join("xclip.stdin");
        let fake = bin.join("xclip");
        fs::write(
            &fake,
            format!(
                "#!/bin/sh\n/bin/cat > '{s}.tmp'; /bin/mv '{s}.tmp' '{s}'\n",
                s = stdin.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        Scratch { root, bin }
    }

    /// `codeless ctl ARGS` against `session`: its status and the JSON on
    /// standard output (success) or standard error (an error).
    fn ctl(&self, session: &str, args: &[&str]) -> (Option<i32>, Value) {
        let output = Command::new(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.root)
            .output()
            .unwrap();
        let json = if output.status.success() {
            &output.stdout
        } else {
            &output.stderr
        };
        let value = serde_json::from_slice(json).unwrap_or_else(|_| panic!("{output:?}"));
        (output.status.code(), value)
    }

    /// The viewer on `file` on a terminal `term`, with the socket of
    /// `session` here, a display and the fake on the `PATH`, once
    /// `wait` is on the screen.
    fn view(&self, term: &str, session: &str, args: &str, file: &Path, wait: &str) -> Harness {
        let script = format!(
            "XDG_RUNTIME_DIR='{}' DISPLAY=:0 PATH='{}' exec '{}' {args} --session {session} '{}'",
            self.root.display(),
            self.bin.display(),
            codeless().display(),
            file.display()
        );
        let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options(term)).unwrap();
        harness.wait_for(|s| s.contains(wait), TIMEOUT).unwrap();
        harness
    }

    /// What the fake `xclip` was given, once it has written it.
    fn copied(&self) -> String {
        let path = self.root.join("xclip.stdin");
        let give_up = std::time::Instant::now() + TIMEOUT;
        loop {
            if let Ok(text) = fs::read_to_string(&path) {
                return text;
            }
            assert!(std::time::Instant::now() < give_up, "xclip never ran");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn clip_copy_by_osc_52_on_a_vt100_is_refused_with_1004_and_writes_no_osc_52() {
    let scratch = Scratch::new("osc52");
    let file = readme();
    let harness = scratch.view("vt100", "o1", "--set clipboard=osc52", &file, "Title");
    let (status, error) = scratch.ctl("o1", &["clip.copy", "text=hello"]);
    assert_eq!(status, Some(1), "{error}");
    assert_eq!(error["code"], 1004, "{error}");
    assert_eq!(error["data"]["kind"], "clip.osc52_unsupported", "{error}");
    quit(&harness);
    let bytes = written(&harness);
    assert!(!bytes.contains("\x1b]52;"), "{bytes:?}");
}

#[test]
fn clip_copy_both_ways_on_a_vt100_goes_natively_and_names_the_osc_52_leg_failed() {
    let scratch = Scratch::new("both");
    let file = readme();
    let harness = scratch.view(
        "vt100",
        "b1",
        "--set clipboard=osc52+native",
        &file,
        "Title",
    );
    let (status, result) = scratch.ctl("b1", &["clip.copy", "text=hello"]);
    assert_eq!(status, Some(0), "{result}");
    assert_eq!(result["bytes"], 5, "{result}");
    assert_eq!(result["failed"]["mechanism"], "osc52", "{result}");
    assert_eq!(
        result["failed"]["kind"], "clip.osc52_unsupported",
        "{result}"
    );
    assert_eq!(scratch.copied(), "hello");
    quit(&harness);
    let bytes = written(&harness);
    assert!(!bytes.contains("\x1b]52;"), "{bytes:?}");
}

#[test]
fn clip_copy_by_osc_52_on_an_xterm_still_sends_it() {
    let scratch = Scratch::new("xterm");
    let file = readme();
    let harness = scratch.view(
        "xterm-256color",
        "x1",
        "--set clipboard=osc52",
        &file,
        "Title",
    );
    let (status, result) = scratch.ctl("x1", &["clip.copy", "text=hello"]);
    assert_eq!(status, Some(0), "{result}");
    assert_eq!(result["bytes"], 5, "{result}");
    harness
        .wait_for_output(
            |bytes| String::from_utf8_lossy(bytes).contains("\x1b]52;c;aGVsbG8=\x1b\\"),
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}
