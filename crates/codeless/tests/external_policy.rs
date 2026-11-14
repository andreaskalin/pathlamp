//! The external URL policy (`nav.external_open`, `nav.external_command`),
//! as a black box: the real binary on a PTY, with spies. The URL of a link
//! in a viewed file is file content, so these tests are written against an
//! adversary: a URL that tries to write to the terminal, to become a second
//! argument, to be read by a shell, or to start a browser.
//!
//! Spies: a scratch directory is first on `PATH` and holds fake `xdg-open`,
//! `open`, `sensible-browser`, ... that each leave a marker file; the
//! configured program is a script that writes its arguments NUL-separated
//! (so an embedded newline cannot fake a second argument) and their count;
//! the clipboard is observed through `clipboard=command:<script>`, which
//! writes the text it is given to a file.
//!
//! Decisions the tests pin where the story is silent (see also the
//! in-process file `codeless-tui/tests/external_policy.rs`):
//!
//! * A URL with any control character (ESC, BEL, C1, DEL, CR, LF, NEL) or
//!   bidirectional control is refused for `copy` and `command`: nothing is
//!   copied or run, the message line says `refused`, shows the URL with the
//!   characters replaced, and the terminal never receives them.
//! * Only `http`, `https` and `mailto` URLs are passed to the configured
//!   command; any other (`ftp`, `ftps`, which `nav.follow` still calls
//!   external) is shown and not acted on under `command`.
//! * An unreachable or unconfigured command is an error in the message
//!   line; nothing is spawned and nothing is copied.
//! * `ask` answered yes does what `copy` does, never the command.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use codeless_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a detached spawn that should not happen is given to happen.
const GRACE: Duration = Duration::from_millis(700);
const SIZE: Size = Size {
    cols: 120,
    rows: 24,
};
const SIGNALS: [&str; 4] = ["SSH_CONNECTION", "SSH_TTY", "DISPLAY", "WAYLAND_DISPLAY"];
const URL: &str = "https://example.org/page?q=1&r=2#top";
/// Programs a careless implementation might start to open a URL.
const BROWSERS: [&str; 8] = [
    "xdg-open",
    "open",
    "sensible-browser",
    "x-www-browser",
    "firefox",
    "wslview",
    "start",
    "cmd.exe",
];

fn codeless() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_codeless"))
}

/// A private directory with the spies, removed on drop.
struct Rig(PathBuf);

impl Rig {
    fn new() -> Rig {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-ext-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("marks")).unwrap();
        let rig = Rig(dir);
        for name in BROWSERS {
            let body = format!("echo \"$0 $*\" >> '{}/marks/{name}'", rig.0.display());
            rig.script_in("bin", name, &body);
        }
        rig
    }

    fn script_in(&self, dir: &str, name: &str, body: &str) -> PathBuf {
        let path = self.0.join(dir).join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The program the `command` policy is configured with: it writes its
    /// arguments, each followed by a NUL, to `args` and then their count to
    /// `count`; `delay` seconds after it started.
    fn arg_spy(&self, name: &str, delay: u32) -> PathBuf {
        let out = self.path(name);
        let body = format!(
            "sleep {delay}\n\
             for a in \"$@\"; do printf '%s\\0' \"$a\"; done > '{out}.args'\n\
             printf '%s' \"$#\" > '{out}.tmp'; mv '{out}.tmp' '{out}'",
            out = out.display()
        );
        self.script_in(".", &format!("{name}.sh"), &body)
    }

    /// The `clipboard` option value that writes the text it is given to
    /// the file `clip`.
    fn sink(&self) -> String {
        let sink = self.script_in(".", "sink.sh", "cat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"");
        format!(
            "clipboard=command:{} {}",
            sink.display(),
            self.path("clip").display()
        )
    }

    /// A markdown file that is one link to `url`, then filler.
    fn document(&self, url: &str) -> PathBuf {
        let mut text = String::from("[x](<");
        for c in url.chars() {
            if c.is_ascii_graphic() || c == ' ' {
                text.push(c);
            } else {
                text.push_str(&format!("&#{};", u32::from(c)));
            }
        }
        text.push_str(">)\n");
        for n in 1..=30 {
            text.push_str(&format!("\nparagraph {n}\n"));
        }
        let path = self.path("d.md");
        fs::write(&path, text).unwrap();
        path
    }

    fn ctl(&self, session: &str, args: &[&str]) -> Output {
        common::command(codeless())
            .args(["ctl", "--session", session])
            .args(args)
            .env("XDG_RUNTIME_DIR", &self.0)
            .output()
            .unwrap()
    }

    fn ok(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn err(&self, session: &str, args: &[&str]) -> Value {
        let output = self.ctl(session, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    /// The names of the browsers that were started.
    fn started(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.0.join("marks"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Waits for the arg spy `name` to finish, then the arguments it saw.
    fn arguments(&self, name: &str) -> Vec<Vec<u8>> {
        let out = self.path(name);
        let give_up = Instant::now() + TIMEOUT;
        while !out.exists() {
            assert!(Instant::now() < give_up, "{name} never ran");
            std::thread::sleep(Duration::from_millis(10));
        }
        let count: usize = fs::read_to_string(&out).unwrap().parse().unwrap();
        let raw = fs::read(self.path(&format!("{name}.args"))).unwrap();
        let mut args: Vec<Vec<u8>> = raw.split(|b| *b == 0).map(<[u8]>::to_vec).collect();
        assert_eq!(args.pop(), Some(Vec::new()), "every argument ends in NUL");
        assert_eq!(args.len(), count, "the program counted {count} arguments");
        args
    }

    fn ran(&self, name: &str) -> bool {
        self.path(name).exists()
    }

    fn clipped(&self) -> Option<Vec<u8>> {
        fs::read(self.path("clip")).ok()
    }

    fn clip_text(&self, want: &[u8]) {
        let give_up = Instant::now() + TIMEOUT;
        while self.clipped().as_deref() != Some(want) {
            assert!(
                Instant::now() < give_up,
                "the clipboard command never got the text"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The viewer on a document that is one link to `url`, started with the
/// spies first on `PATH` and none of the variables `auto` reads, once its
/// first frame is up.
fn viewer(rig: &Rig, session: &str, url: &str, set: &[&str]) -> Harness {
    let unset: String = SIGNALS.iter().map(|name| format!(" -u {name}")).collect();
    let sets: String = set.iter().map(|s| format!(" --set '{s}'")).collect();
    let line = format!(
        "XDG_RUNTIME_DIR='{dir}' exec env{unset} PATH='{dir}/bin:/usr/bin:/bin' '{bin}' --no-query{sets} --session {session} '{doc}'",
        dir = rig.0.display(),
        bin = codeless().display(),
        doc = rig.document(url).display(),
    );
    let options = Options {
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness
        .wait_for(|s| s.rows().iter().any(|r| !r.is_empty()), TIMEOUT)
        .unwrap();
    harness
}

fn set(rig: &Rig, session: &str, name: &str, value: &str) {
    rig.ok(
        session,
        &[
            "config.set",
            &format!("name={name}"),
            &format!("value={value}"),
        ],
    );
}

/// Focuses the first link and follows it.
fn follow(harness: &Harness) {
    harness.send_keys("\t").unwrap();
    harness.send_keys("\r").unwrap();
}

fn status(harness: &Harness) -> String {
    harness.screen().rows().last().unwrap().clone()
}

fn wait_status(harness: &Harness, what: &str, want: impl Fn(&str) -> bool) -> String {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        let row = status(harness);
        if want(&row) {
            return row;
        }
        assert!(
            Instant::now() < give_up,
            "{what}: the status line is {row:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

fn osc52_payloads(output: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = output;
    while let Some(at) = rest.find("\x1b]52;") {
        rest = &rest[at + 5..];
        let end = rest
            .find("\x1b\\")
            .expect("an OSC 52 sequence is terminated");
        found.push(rest[..end].to_owned());
        rest = &rest[end..];
    }
    found
}

fn base64_decode(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {c}"),
    };
    let mut out = Vec::new();
    let mut bits = 0u32;
    let mut have = 0;
    for c in text.bytes().filter(|c| *c != b'=') {
        bits = (bits << 6) | u32::from(value(c));
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    out
}

/// What the terminal must never be sent because a link's text contained
/// it: the hostile URLs below carry these.
fn assert_nothing_raw(harness: &Harness, what: &str) {
    let out = written(harness);
    for bad in [
        "\x1b]0;PWNED",
        "PWNED\x07",
        "\x1b[31mRED",
        "\x07",
        "\u{9b}",
        "\u{9c}",
        "\u{85}",
        "\x7f",
        "\u{202e}",
        "\u{2066}",
        "\u{200f}",
    ] {
        assert!(!out.contains(bad), "{what}: {bad:?} reached the terminal");
    }
}

/// URLs that carry a character that is refused, named.
const HOSTILE: &[(&str, &str)] = &[
    ("osc", "https://evil.example/a\u{1b}]0;PWNED\u{7}b"),
    ("csi", "https://evil.example/a\u{1b}[31mRED"),
    ("c1 csi", "https://evil.example/\u{9b}31mRED"),
    ("c1 st", "https://evil.example/a\u{9c}b"),
    ("del", "https://evil.example/a\u{7f}b"),
    ("lf", "https://evil.example/a\nb"),
    ("rlo", "https://evil.example/a\u{202e}b"),
    ("isolate", "https://evil.example/a\u{2066}b"),
    ("mark", "https://evil.example/a\u{200f}b"),
    ("mailto", "mailto:a@b.c\u{1b}[31mRED"),
];

// 1. The default policy copies.

#[test]
fn the_default_policy_copies_the_url_as_one_osc_52_sequence() {
    let rig = Rig::new();
    let h = viewer(&rig, "d1", URL, &["clipboard=osc52"]);
    follow(&h);
    wait_status(&h, "copied", |r| r.contains(&format!("copied: {URL}")));
    let sequences = osc52_payloads(&written(&h));
    assert_eq!(sequences.len(), 1, "{sequences:?}");
    let payload = sequences[0].strip_prefix("c;").expect("the c selection");
    assert_eq!(base64_decode(payload), URL.as_bytes());
}

#[test]
fn the_default_policy_hands_the_exact_url_to_the_clipboard_command() {
    let rig = Rig::new();
    let url = "https://e.org/a b \"q\" 'r' $(touch pwned) `id`; x | y & z";
    let h = viewer(&rig, "d2", url, &[&rig.sink()]);
    follow(&h);
    rig.clip_text(url.as_bytes());
    wait_status(&h, "copied", |r| r.contains("copied: https://e.org/a b"));
    assert!(!rig.path("pwned").exists());
    assert!(!Path::new("pwned").exists());
}

#[test]
fn following_through_the_hints_copies_the_url_too() {
    let rig = Rig::new();
    let h = viewer(&rig, "d3", URL, &[&rig.sink()]);
    h.send_keys("fa").unwrap();
    rig.clip_text(URL.as_bytes());
}

#[test]
fn when_clip_copy_refuses_the_message_line_shows_why_and_nothing_is_copied() {
    let rig = Rig::new();
    let h = viewer(&rig, "r1", URL, &["clipboard=off"]);
    follow(&h);
    let row = wait_status(&h, "refusal", |r| r.contains("copying is off"));
    assert!(!row.contains("copied:"), "{row}");
    std::thread::sleep(GRACE);
    assert!(!written(&h).contains("\x1b]52;"));
}

#[test]
fn a_url_too_large_for_one_copy_is_refused_and_not_truncated() {
    let rig = Rig::new();
    let url = format!("https://example.org/{}", "a".repeat(80_000));
    let h = viewer(&rig, "r2", &url, &[&rig.sink()]);
    follow(&h);
    let row = wait_status(&h, "refusal", |r| r.contains("at most"));
    assert!(!row.contains("copied:"), "{row}");
    std::thread::sleep(GRACE);
    assert_eq!(rig.clipped(), None, "no part of it was copied");
}

// 2. ask.

#[test]
fn ask_does_nothing_before_the_answer_and_yes_copies_as_copy_does() {
    let rig = Rig::new();
    let h = viewer(&rig, "a1", URL, &["clipboard=osc52"]);
    set(&rig, "a1", "nav.external_open", "ask");
    follow(&h);
    let row = wait_status(&h, "prompt", |r| r.contains("y/n"));
    assert!(row.contains(URL), "{row}");
    std::thread::sleep(GRACE);
    assert!(
        !written(&h).contains("\x1b]52;"),
        "copied before the answer"
    );
    h.send_keys("y").unwrap();
    wait_status(&h, "copied", |r| r.contains(&format!("copied: {URL}")));
    let sequences = osc52_payloads(&written(&h));
    assert_eq!(sequences.len(), 1);
    assert_eq!(
        base64_decode(sequences[0].strip_prefix("c;").unwrap()),
        URL.as_bytes()
    );
    assert!(rig.started().is_empty());
}

#[test]
fn ask_answered_no_or_esc_copies_nothing_and_runs_nothing() {
    for (n, answer) in ["n", "esc"].into_iter().enumerate() {
        let rig = Rig::new();
        let spy = rig.arg_spy("spy", 0);
        let session = format!("a2{n}");
        let h = viewer(&rig, &session, URL, &[&rig.sink()]);
        set(&rig, &session, "nav.external_open", "ask");
        set(
            &rig,
            &session,
            "nav.external_command",
            spy.to_str().unwrap(),
        );
        follow(&h);
        wait_status(&h, "prompt", |r| r.contains("y/n"));
        if answer == "n" {
            h.send_keys("n").unwrap();
        } else {
            rig.ok(&session, &["keys.feed", "keys=esc"]);
        }
        wait_status(&h, "closed", |r| !r.contains("y/n"));
        std::thread::sleep(GRACE);
        assert_eq!(rig.clipped(), None, "{answer}");
        assert!(!rig.ran("spy"), "{answer}: ask never runs the command");
        assert!(rig.started().is_empty(), "{answer}");
    }
}

// 3. command.

#[test]
fn the_command_is_run_with_the_url_as_its_single_argument_and_the_clipboard_is_not_touched() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "c1", URL, &[&rig.sink()]);
    set(&rig, "c1", "nav.external_open", "command");
    set(&rig, "c1", "nav.external_command", spy.to_str().unwrap());
    follow(&h);
    assert_eq!(rig.arguments("spy"), [URL.as_bytes().to_vec()]);
    std::thread::sleep(GRACE);
    assert_eq!(rig.clipped(), None);
    assert!(rig.started().is_empty());
}

#[test]
fn the_command_policy_does_not_write_an_osc_52_sequence() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "c2", URL, &["clipboard=osc52"]);
    set(&rig, "c2", "nav.external_open", "command");
    set(&rig, "c2", "nav.external_command", spy.to_str().unwrap());
    follow(&h);
    rig.arguments("spy");
    std::thread::sleep(GRACE);
    assert!(!written(&h).contains("\x1b]52;"));
}

#[test]
fn fixed_arguments_of_the_command_come_first_and_the_url_last() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "c3", URL, &[]);
    set(&rig, "c3", "nav.external_open", "command");
    set(
        &rig,
        "c3",
        "nav.external_command",
        &format!("{} --flag  -x", spy.display()),
    );
    follow(&h);
    assert_eq!(
        rig.arguments("spy"),
        [b"--flag".to_vec(), b"-x".to_vec(), URL.as_bytes().to_vec()]
    );
}

#[test]
fn following_through_the_hints_runs_the_command_too() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "c4", URL, &[]);
    set(&rig, "c4", "nav.external_open", "command");
    set(&rig, "c4", "nav.external_command", spy.to_str().unwrap());
    h.send_keys("fa").unwrap();
    assert_eq!(rig.arguments("spy"), [URL.as_bytes().to_vec()]);
}

#[test]
fn a_url_is_one_argument_byte_for_byte_whatever_a_shell_would_make_of_it() {
    let urls = |rig: &Rig| {
        let pwned = rig.path("pwned");
        vec![
            "https://e.org/a b c".to_owned(),
            "https://e.org/\"q\" 'r' x".to_owned(),
            format!("https://e.org/$(touch {})", pwned.display()),
            format!("https://e.org/`touch {}`", pwned.display()),
            format!("https://e.org/a;touch {}", pwned.display()),
            format!("https://e.org/a|touch {}", pwned.display()),
            format!("https://e.org/a&touch {}&", pwned.display()),
            "https://e.org/--help -e".to_owned(),
            "https://e.org/*?[a]{b,c}~".to_owned(),
            "https://e.org/\\n%s%n".to_owned(),
            "https://e.org/\u{e5}\u{4e2d}\u{1f600}".to_owned(),
            "mailto:a@b.c?subject=-x --y".to_owned(),
        ]
    };
    for n in 0..urls(&Rig::new()).len() {
        let rig = Rig::new();
        let url = &urls(&rig)[n];
        let spy = rig.arg_spy("spy", 0);
        let session = format!("c5{n}");
        let h = viewer(&rig, &session, url, &[]);
        set(&rig, &session, "nav.external_open", "command");
        set(
            &rig,
            &session,
            "nav.external_command",
            spy.to_str().unwrap(),
        );
        follow(&h);
        assert_eq!(rig.arguments("spy"), [url.as_bytes().to_vec()], "{url}");
        std::thread::sleep(Duration::from_millis(100));
        assert!(!rig.path("pwned").exists(), "{url}: a shell ran it");
        assert!(rig.started().is_empty(), "{url}");
    }
}

#[test]
fn the_command_policy_with_no_command_is_an_error_and_spawns_and_copies_nothing() {
    let rig = Rig::new();
    let h = viewer(&rig, "c6", URL, &[&rig.sink()]);
    set(&rig, "c6", "nav.external_open", "command");
    follow(&h);
    let row = wait_status(&h, "error", |r| r.contains("nav.external_command"));
    assert!(!row.contains("copied:"), "{row}");
    std::thread::sleep(GRACE);
    assert_eq!(rig.clipped(), None);
    assert!(rig.started().is_empty());
}

#[test]
fn a_command_that_cannot_be_started_is_an_error_naming_it() {
    let rig = Rig::new();
    let h = viewer(&rig, "c7", URL, &[&rig.sink()]);
    set(&rig, "c7", "nav.external_open", "command");
    set(&rig, "c7", "nav.external_command", "/no/such/opener --x");
    follow(&h);
    wait_status(&h, "error", |r| r.contains("/no/such/opener"));
    std::thread::sleep(GRACE);
    assert_eq!(rig.clipped(), None);
    assert!(rig.started().is_empty());
}

#[test]
fn the_command_is_not_awaited_and_the_viewer_stays_responsive() {
    let rig = Rig::new();
    let spy = rig.arg_spy("slow", 2);
    let h = viewer(&rig, "c8", URL, &[]);
    set(&rig, "c8", "nav.external_open", "command");
    set(&rig, "c8", "nav.external_command", spy.to_str().unwrap());
    follow(&h);
    std::thread::sleep(Duration::from_millis(150));
    let started = Instant::now();
    rig.ok("c8", &["rpc.ping"]);
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "the loop was blocked for {:?}",
        started.elapsed()
    );
    assert_eq!(rig.arguments("slow"), [URL.as_bytes().to_vec()]);
}

#[test]
fn only_http_https_and_mailto_urls_are_passed_to_the_command() {
    for (n, url) in ["ftp://h.example/f", "ftps://h.example/f"]
        .into_iter()
        .enumerate()
    {
        let rig = Rig::new();
        let spy = rig.arg_spy("spy", 0);
        let session = format!("c9{n}");
        let h = viewer(&rig, &session, url, &[&rig.sink()]);
        set(&rig, &session, "nav.external_open", "command");
        set(
            &rig,
            &session,
            "nav.external_command",
            spy.to_str().unwrap(),
        );
        follow(&h);
        wait_status(&h, "shown", |r| r.contains(url));
        std::thread::sleep(GRACE);
        assert!(!rig.ran("spy"), "{url}");
        assert_eq!(rig.clipped(), None, "{url}");
    }
}

#[test]
fn the_http_scheme_is_passed_to_the_command_in_any_case() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "ca", "HTTP://Example.org/X", &[]);
    set(&rig, "ca", "nav.external_open", "command");
    set(&rig, "ca", "nav.external_command", spy.to_str().unwrap());
    follow(&h);
    assert_eq!(rig.arguments("spy"), [b"HTTP://Example.org/X".to_vec()]);
}

// 4. No other process, under each policy.

#[test]
fn no_browser_is_started_under_the_copy_policy() {
    let rig = Rig::new();
    let h = viewer(&rig, "n1", URL, &[&rig.sink()]);
    follow(&h);
    rig.clip_text(URL.as_bytes());
    std::thread::sleep(GRACE);
    assert!(rig.started().is_empty(), "{:?}", rig.started());
}

#[test]
fn no_browser_is_started_under_the_ask_policy_before_or_after_the_answer() {
    let rig = Rig::new();
    let h = viewer(&rig, "n2", URL, &[&rig.sink()]);
    set(&rig, "n2", "nav.external_open", "ask");
    follow(&h);
    wait_status(&h, "prompt", |r| r.contains("y/n"));
    std::thread::sleep(GRACE);
    assert!(rig.started().is_empty(), "{:?}", rig.started());
    h.send_keys("y").unwrap();
    rig.clip_text(URL.as_bytes());
    std::thread::sleep(GRACE);
    assert!(rig.started().is_empty(), "{:?}", rig.started());
}

#[test]
fn only_the_configured_program_is_started_under_the_command_policy() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let h = viewer(&rig, "n3", URL, &[&rig.sink()]);
    set(&rig, "n3", "nav.external_open", "command");
    set(&rig, "n3", "nav.external_command", spy.to_str().unwrap());
    follow(&h);
    rig.arguments("spy");
    std::thread::sleep(GRACE);
    assert!(rig.started().is_empty(), "{:?}", rig.started());
}

#[test]
fn no_browser_is_started_when_the_command_policy_has_nothing_to_run() {
    let rig = Rig::new();
    let h = viewer(&rig, "n4", URL, &[]);
    set(&rig, "n4", "nav.external_open", "command");
    follow(&h);
    wait_status(&h, "error", |r| r.contains("nav.external_command"));
    std::thread::sleep(GRACE);
    assert!(rig.started().is_empty(), "{:?}", rig.started());
}

// 5. Hostile URLs.

#[test]
fn a_hostile_url_is_refused_for_copy_and_never_reaches_the_terminal_or_the_clipboard() {
    for (n, (name, url)) in HOSTILE.iter().enumerate() {
        let rig = Rig::new();
        let session = format!("h1{n}");
        let h = viewer(&rig, &session, url, &[&rig.sink()]);
        follow(&h);
        let row = wait_status(&h, name, |r| r.contains("refused"));
        assert!(!row.contains("copied:"), "{name}: {row}");
        assert!(!row.chars().any(char::is_control), "{name}: {row:?}");
        std::thread::sleep(GRACE);
        assert_eq!(rig.clipped(), None, "{name}: copied");
        assert_nothing_raw(&h, name);
    }
}

#[test]
fn a_hostile_url_under_osc52_is_refused_and_no_sequence_is_written() {
    for (n, (name, url)) in HOSTILE.iter().enumerate() {
        let rig = Rig::new();
        let session = format!("h2{n}");
        let h = viewer(&rig, &session, url, &["clipboard=osc52"]);
        follow(&h);
        wait_status(&h, name, |r| r.contains("refused"));
        std::thread::sleep(GRACE);
        assert!(!written(&h).contains("\x1b]52;"), "{name}");
        assert_nothing_raw(&h, name);
    }
}

#[test]
fn a_hostile_url_is_not_passed_to_the_configured_command() {
    for (n, (name, url)) in HOSTILE.iter().enumerate() {
        let rig = Rig::new();
        let spy = rig.arg_spy("spy", 0);
        let session = format!("h3{n}");
        let h = viewer(&rig, &session, url, &[&rig.sink()]);
        set(&rig, &session, "nav.external_open", "command");
        set(
            &rig,
            &session,
            "nav.external_command",
            spy.to_str().unwrap(),
        );
        follow(&h);
        let row = wait_status(&h, name, |r| r.contains("refused"));
        assert!(!row.chars().any(char::is_control), "{name}: {row:?}");
        std::thread::sleep(GRACE);
        assert!(!rig.ran("spy"), "{name}: the program was run");
        assert_eq!(rig.clipped(), None, "{name}");
        assert_nothing_raw(&h, name);
    }
}

#[test]
fn a_hostile_url_in_the_ask_prompt_is_shown_clean_and_refused_on_yes() {
    for (n, (name, url)) in HOSTILE.iter().enumerate() {
        let rig = Rig::new();
        let session = format!("h4{n}");
        let h = viewer(&rig, &session, url, &[&rig.sink()]);
        set(&rig, &session, "nav.external_open", "ask");
        follow(&h);
        let row = wait_status(&h, name, |r| r.contains("y/n") || r.contains("refused"));
        assert!(!row.chars().any(char::is_control), "{name}: {row:?}");
        assert_nothing_raw(&h, name);
        h.send_keys("y").unwrap();
        std::thread::sleep(GRACE);
        assert_eq!(rig.clipped(), None, "{name}: copied");
        assert_nothing_raw(&h, name);
    }
}

// 6. The options.

#[test]
fn the_options_are_listed_with_descriptions_and_schema() {
    let rig = Rig::new();
    let h = viewer(&rig, "o1", URL, &[]);
    let list = rig.ok("o1", &["config.list"]);
    let options = list["options"].as_array().unwrap();
    for name in ["nav.external_open", "nav.external_command"] {
        let entry = options
            .iter()
            .find(|o| o["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {list}"));
        assert!(!entry["description"].as_str().unwrap().is_empty(), "{name}");
        assert!(entry["schema"].is_object(), "{name}");
    }
    let open = options
        .iter()
        .find(|o| o["name"] == "nav.external_open")
        .unwrap();
    assert_eq!(open["default"], "copy");
    drop(h);
}

#[test]
fn nav_external_open_takes_copy_command_or_ask_and_nothing_else() {
    let rig = Rig::new();
    let h = viewer(&rig, "o2", URL, &[]);
    for value in ["ask", "command", "copy"] {
        set(&rig, "o2", "nav.external_open", value);
        assert_eq!(
            rig.ok("o2", &["config.get", "name=nav.external_open"]),
            json!(value)
        );
    }
    for bad in ["browser", "Copy", "", "xdg-open"] {
        let error = rig.err(
            "o2",
            &[
                "config.set",
                "name=nav.external_open",
                &format!("value={bad}"),
            ],
        );
        assert_eq!(error["code"], -32602, "{bad}: {error}");
    }
    assert_eq!(
        rig.ok("o2", &["config.get", "name=nav.external_open"]),
        json!("copy")
    );
    drop(h);
}

#[test]
fn the_options_can_be_given_on_the_command_line() {
    let rig = Rig::new();
    let spy = rig.arg_spy("spy", 0);
    let command = format!("nav.external_command={} --from-flag", spy.display());
    let h = viewer(&rig, "o3", URL, &["nav.external_open=command", &command]);
    follow(&h);
    assert_eq!(
        rig.arguments("spy"),
        [b"--from-flag".to_vec(), URL.as_bytes().to_vec()]
    );
}
