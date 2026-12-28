//! Tier C, old terminals (`TERM=vt100`, `linux`, `dumb`): the real
//! binary in a PTY, with the criteria on the raw bytes it writes, since
//! no hardware is at hand. Under the console class pathlamp writes no
//! mode, colour or OSC sequence the terminal is not known to take.

#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Modes, Options, Size};
use serde_json::Value;

/// Generous, so a loaded CI machine does not fail a test; every wait
/// ends as soon as its predicate holds.
const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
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
        ..Options::default()
    }
}

/// `pathlamp ARGS FILE` under `sh -c` on a terminal `term`, once `wait`
/// text is on the screen.
fn viewing(term: &str, args: &str, file: &Path, wait: &str) -> Harness {
    let script = format!(
        "exec '{}' {args} '{}'",
        pathlamp().display(),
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

/// Every CSI sequence in `bytes`: its parameter bytes and final byte.
fn csi_sequences(bytes: &str) -> Vec<(String, char)> {
    let mut found = Vec::new();
    let mut rest = bytes;
    while let Some(at) = rest.find("\x1b[") {
        rest = &rest[at + 2..];
        let params: String = rest
            .chars()
            .take_while(|c| ('\x30'..='\x3f').contains(c))
            .collect();
        let after = &rest[params.len()..];
        let after = after.trim_start_matches(|c| ('\x20'..='\x2f').contains(&c));
        if let Some(last) = after.chars().next() {
            found.push((params, last));
        }
    }
    found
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

// vt100: no colour, no OSC, no mode it does not have; keys still work
// and the terminal is left as the shell had it.

/// The modes a shell expects to find.
const RESTORED: Modes = Modes {
    raw: false,
    alternate_screen: false,
    cursor_visible: true,
    bracketed_paste: false,
};

/// What the shell prints once pathlamp has exited: it lands where
/// pathlamp left the cursor.
const MARK: &str = "MARK";

/// Mouse reporting modes (X10, normal, button, any-event, focus, and the
/// UTF-8, SGR, urxvt and pixel encodings).
const MOUSE_MODES: [&str; 9] = [
    "9", "1000", "1002", "1003", "1004", "1005", "1006", "1015", "1016",
];

/// Whether an SGR parameter sets a colour (`3x`, `9x`, `38`, and the
/// backgrounds `4x`, `10x`, `48`).
fn is_colour(parameter: &str) -> bool {
    parameter
        .parse::<u8>()
        .is_ok_and(|n| (30..=49).contains(&n) || (90..=97).contains(&n) || (100..=107).contains(&n))
}

#[test]
fn a_vt100_gets_no_colour_osc_mouse_alternate_screen_or_bracketed_paste_and_keys_still_work() {
    let file = readme();
    // Queries on: no `--no-query`.
    let script = format!(
        "'{}' '{}'; status=$?; printf {MARK}; exit $status",
        pathlamp().display(),
        file.display()
    );
    let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options("vt100")).unwrap();
    harness.wait_for(|s| s.contains("Title"), TIMEOUT).unwrap();
    harness.send_keys("jjj").unwrap();
    // One row scrolled: the heading has left the top.
    harness
        .wait_for(|s| s.rows()[2] == "See the page.", TIMEOUT)
        .unwrap();
    harness.send_keys("G").unwrap();
    let last_frame = harness
        .wait_for(|s| s.contains("row-060") && !s.contains("row-001"), TIMEOUT)
        .unwrap();
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert_eq!(status.exit_code(), 0, "{status:?}");

    let bytes = written(&harness);
    assert!(!bytes.contains("\x1b]"), "an OSC in {bytes:?}");
    assert!(!bytes.contains('\u{9d}'), "a C1 OSC in {bytes:?}");
    for (parameters, last) in csi_sequences(&bytes) {
        if last == 'm' {
            assert!(
                !parameters.split([';', ':']).any(is_colour),
                "colour SGR {parameters:?} in {bytes:?}"
            );
        }
        if let Some(modes) = parameters.strip_prefix('?')
            && (last == 'h' || last == 'l')
        {
            for mode in modes.split(';') {
                assert!(
                    !MOUSE_MODES.contains(&mode) && !["47", "1047", "1049", "2004"].contains(&mode),
                    "mode {mode} in {bytes:?}"
                );
            }
        }
    }

    assert_eq!(harness.modes().unwrap(), RESTORED);
    let screen = harness.screen();
    let rows = screen.rows();
    let shown = last_frame.rows();
    assert_eq!(rows[..rows.len() - 1], shown[..shown.len() - 1], "{screen}");
    assert_eq!(rows[rows.len() - 1], MARK, "{screen}");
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
    let output: Output = common::command(pathlamp())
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

// Glyphs: ASCII only on a vt100, even with a UTF-8 locale.

/// Whether `bytes` holds a character of the Box Drawing block
/// (U+2500 to U+257F).
fn has_box_drawing(bytes: &str) -> bool {
    bytes
        .chars()
        .any(|c| ('\u{2500}'..='\u{257f}').contains(&c))
}

#[test]
fn a_vt100_draws_frames_and_rules_in_ascii_with_a_utf8_locale() {
    let file = readme();
    // The harness's locale is C.UTF-8; an xterm gets box drawing for
    // the same document, so the document has frames and rules to draw.
    let xterm = viewing("xterm-256color", "--no-query", &file, "Title");
    quit(&xterm);
    assert!(has_box_drawing(&written(&xterm)));

    let vt100 = viewing("vt100", "--no-query", &file, "Title");
    // Below the title, in a part of the frame that may come later.
    vt100
        .wait_for(|s| s.contains("fn main() {}"), TIMEOUT)
        .unwrap();
    quit(&vt100);
    let bytes = written(&vt100);
    assert!(!has_box_drawing(&bytes), "{bytes:?}");
}

// Keyboard only: the same keys move the cursor to the same line.

/// A document of a hundred rows, `row-001` to `row-100`.
fn rows() -> PathBuf {
    let path = dir("rows").join("rows.txt");
    let text: String = (1..=100).map(|n| format!("row-{n:03}\n")).collect();
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn the_same_keys_leave_the_cursor_on_the_same_line_on_a_vt100_and_an_xterm() {
    let file = rows();
    let lines: Vec<Value> = ["vt100", "xterm-256color"]
        .into_iter()
        .enumerate()
        .map(|(n, term)| {
            let scratch = Scratch::new(&format!("keys{n}"));
            let harness = scratch.view(term, "k1", "--no-query", &file, "row-001");
            harness.send_keys("jjjjjjjjjjkkk5j").unwrap();
            // The first two `j` walk the cursor to the scroll margin, the
            // rest and each `k` scroll one row: row 11 is at the top.
            harness
                .wait_for(|s| s.rows()[1] == "row-011", TIMEOUT)
                .unwrap();
            let (status, cursor) = scratch.ctl("k1", &["view.cursor"]);
            assert_eq!(status, Some(0), "{term}: {cursor}");
            quit(&harness);
            cursor
        })
        .collect();
    assert_eq!(lines[0], lines[1]);
}

// No clipboard and no hyperlinks: the console class and `dumb` say no
// to OSC 52 and OSC 8 from the environment.

#[test]
fn term_caps_says_no_osc_52_and_no_osc_8_from_the_environment() {
    for term in ["vt100", "linux", "dumb"] {
        let output = common::command(pathlamp())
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
/// holding a fake of the native clipboard program (`xclip`, or `pbcopy`
/// on macOS), which records its standard input.
struct Scratch {
    root: tempfile::TempDir,
    bin: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = common::scratch(&format!("tc-{name}-"), "/pathlamp/k1.sock");
        let bin = root.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let stdin = root.path().join("native.stdin");
        let fake = bin.join(common::native_backend().program);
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

    /// `pathlamp ctl ARGS` against `session`: its status and the JSON on
    /// standard output (success) or standard error (an error).
    fn ctl(&self, session: &str, args: &[&str]) -> (Option<i32>, Value) {
        let output = common::command(pathlamp())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", self.root.path())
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
            self.root.path().display(),
            self.bin.display(),
            pathlamp().display(),
            file.display()
        );
        let harness = Harness::spawn("/bin/sh", &["-c", &script], SIZE, options(term)).unwrap();
        harness.wait_for(|s| s.contains(wait), TIMEOUT).unwrap();
        harness
    }

    /// What the fake native program was given, once it has written it.
    fn copied(&self) -> String {
        let path = self.root.path().join("native.stdin");
        let give_up = std::time::Instant::now() + TIMEOUT;
        loop {
            if let Ok(text) = fs::read_to_string(&path) {
                return text;
            }
            assert!(
                std::time::Instant::now() < give_up,
                "the native program never ran"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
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
