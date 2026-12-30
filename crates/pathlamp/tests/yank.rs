//! `sel.yank` as a black box: the real binary in a viewer on a PTY, the
//! real `clip.copy` with a `command:` policy whose program writes its
//! standard input to a file. That file holds exactly the bytes handed
//! over, with no terminal involved. The `command:` mechanism is started,
//! not awaited, so every wait on the file has a timeout.
#![cfg(unix)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };
const CAP: usize = 74_994;

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

/// A private runtime directory with the clipboard sink script in it,
/// removed on drop.
struct Scratch(tempfile::TempDir);

impl Scratch {
    fn new() -> Scratch {
        let dir = tempfile::Builder::new().prefix("cl-yk-").tempdir().unwrap();
        let sink = dir.path().join("sink");
        fs::write(&sink, "#!/bin/sh\ncat > \"$1.tmp\"; mv \"$1.tmp\" \"$1\"\n").unwrap();
        fs::set_permissions(&sink, fs::Permissions::from_mode(0o755)).unwrap();
        Scratch(dir)
    }

    fn out(&self) -> PathBuf {
        self.0.path().join("out")
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn ctl(&self, session: &str, method: &str, params: &Value) -> Output {
        common::command(pathlamp())
            .args(["ctl", "--session", session, method, "--json"])
            .arg(params.to_string())
            .env("XDG_RUNTIME_DIR", self.0.path())
            .output()
            .unwrap()
    }

    fn ok(&self, session: &str, method: &str, params: Value) -> Value {
        let output = self.ctl(session, method, &params);
        assert_eq!(output.status.code(), Some(0), "{method}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }

    fn err(&self, session: &str, method: &str, params: Value) -> Value {
        let output = self.ctl(session, method, &params);
        assert_eq!(output.status.code(), Some(1), "{method}: {output:?}");
        serde_json::from_slice(&output.stderr).unwrap()
    }

    fn set(&self, session: &str, start: usize, end: usize) {
        self.ok(
            session,
            "sel.set",
            json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
        );
    }

    fn yank(&self, session: &str, target: &str) -> Value {
        self.ok(session, "sel.yank", json!({"target": target}))
    }

    /// The bytes handed to the clipboard program, once it has them.
    fn handed(&self) -> Vec<u8> {
        let give_up = Instant::now() + TIMEOUT;
        loop {
            if let Ok(bytes) = fs::read(self.out()) {
                return bytes;
            }
            assert!(
                Instant::now() < give_up,
                "the clipboard program got nothing"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// That nothing was handed over, as far as a short wait can tell.
    fn assert_nothing_handed(&self) {
        std::thread::sleep(Duration::from_millis(300));
        assert!(!self.out().exists(), "the clipboard program got text");
    }
}

/// The viewer on `file`, with the clipboard policy a `command:` that
/// writes to `scratch.out()`, once its first frame is up.
fn view(scratch: &Scratch, session: &str, file: &Path, set: &[&str]) -> Harness {
    let policy = format!(
        "clipboard=command:{} {}",
        scratch.0.path().join("sink").display(),
        scratch.out().display()
    );
    let sets: String = set.iter().map(|s| format!(" --set '{s}'")).collect();
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' --no-query --set '{policy}'{sets} --session {session} '{}'",
        scratch.0.path().display(),
        pathlamp().display(),
        file.display()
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

/// A character a clipboard must not receive.
fn forbidden(text: &str) -> Option<char> {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().find_map(|(i, &c)| {
        let bad = match c {
            '\t' | '\n' => false,
            '\r' => chars.get(i + 1) != Some(&'\n'),
            '\u{0}'..='\u{1f}' | '\u{7f}'..='\u{9f}' => true,
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => true,
            _ => false,
        };
        bad.then_some(c)
    })
}

const WORDS: &str = "alpha beta gamma delta\n\nsecond line here\n\nthird end\n";

#[test]
fn yanking_three_selected_words_hands_the_command_exactly_those_words() {
    let scratch = Scratch::new();
    let file = scratch.file("words.md", WORDS.as_bytes());
    let _viewer = view(&scratch, "y1", &file, &[]);
    scratch.set("y1", 0, 16);
    assert_eq!(
        scratch.yank("y1", "selection"),
        json!({"bytes": 16, "truncated": false})
    );
    assert_eq!(scratch.handed(), b"alpha beta gamma");
    scratch.err("y1", "sel.get", json!({}));
}

#[test]
fn yanking_the_selection_with_none_is_1002_and_nothing_reaches_the_command() {
    let scratch = Scratch::new();
    let file = scratch.file("words.md", WORDS.as_bytes());
    let _viewer = view(&scratch, "y2", &file, &[]);
    let error = scratch.err("y2", "sel.yank", json!({"target": "selection"}));
    assert_eq!(error["code"], 1002, "{error}");
    scratch.assert_nothing_handed();
}

#[test]
fn a_selection_above_the_cap_is_1003_clip_too_large_nothing_is_handed_and_it_stays_active() {
    let scratch = Scratch::new();
    let file = scratch.file("big.txt", format!("{}\n", "a".repeat(CAP + 6)).as_bytes());
    let _viewer = view(&scratch, "y3", &file, &[]);
    scratch.set("y3", 0, CAP + 6);
    let error = scratch.err("y3", "sel.yank", json!({"target": "selection"}));
    assert_eq!(error["code"], 1003, "{error}");
    assert_eq!(error["data"]["kind"], "clip.too_large");
    scratch.assert_nothing_handed();
    let kept = scratch.ok("y3", "sel.get", json!({}));
    assert_eq!(kept["range"]["end"]["offset"], CAP + 6);
}

#[test]
fn the_line_is_handed_over_without_the_gutter_when_line_numbers_are_on() {
    let scratch = Scratch::new();
    let file = scratch.file("words.md", WORDS.as_bytes());
    let _viewer = view(&scratch, "y4", &file, &["view.line_numbers=true"]);
    scratch.ok("y4", "view.cursor", json!({"line": 3}));
    scratch.yank("y4", "line");
    assert_eq!(scratch.handed(), b"second line here");
}

#[test]
fn the_location_is_handed_over_as_path_colon_line_on_one_line() {
    let scratch = Scratch::new();
    let file = scratch.file("words.md", WORDS.as_bytes());
    let _viewer = view(&scratch, "y5", &file, &[]);
    let info = scratch.ok("y5", "session.info", json!({}));
    let path = info["location"]["path"].as_str().unwrap().to_owned();
    scratch.ok("y5", "view.cursor", json!({"line": 3}));
    scratch.yank("y5", "location");
    assert_eq!(scratch.handed(), format!("{path}:3").as_bytes());
}

#[test]
fn a_hostile_selection_reaches_the_command_as_doc_texts_sanitised_text() {
    let scratch = Scratch::new();
    let hostile =
        "red \u{1b}[31mbold\u{7} c1\u{9b}x del\u{7f} bidi\u{202e}end\tafter\nsecond\r\nthird\n";
    let file = scratch.file("hostile.txt", hostile.as_bytes());
    let _viewer = view(&scratch, "y6", &file, &[]);
    let wanted = scratch.ok("y6", "doc.text", json!({"path": file}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(forbidden(&wanted), None, "doc.text is the reference");
    scratch.set("y6", 0, hostile.len());
    let got = scratch.ok("y6", "sel.get", json!({}));
    assert_eq!(got["text"], wanted.as_str());
    scratch.yank("y6", "selection");
    let handed = String::from_utf8(scratch.handed()).unwrap();
    assert_eq!(forbidden(&handed), None, "{handed:?}");
    assert_eq!(handed, wanted);
}

#[test]
fn a_file_name_with_a_control_and_a_newline_never_reaches_the_command_as_one() {
    let scratch = Scratch::new();
    let file = scratch.file("we\u{1b}[31mird\nname.txt", b"one\ntwo\n");
    let _viewer = view(&scratch, "y7", &file, &[]);
    let output = scratch.ctl("y7", "sel.yank", &json!({"target": "location"}));
    match output.status.code() {
        Some(1) => {
            let error: Value = serde_json::from_slice(&output.stderr).unwrap();
            assert_ne!(error["code"], -32601, "sel.yank is not a command: {error}");
            scratch.assert_nothing_handed();
        }
        Some(0) => {
            let handed = String::from_utf8(scratch.handed()).unwrap();
            assert_eq!(forbidden(&handed), None, "{handed:?}");
            assert!(
                !handed.contains('\n') && !handed.contains('\r'),
                "{handed:?}"
            );
        }
        other => panic!("{other:?}: {output:?}"),
    }
}

#[test]
fn the_link_of_a_listed_file_with_a_hash_sign_in_its_name_is_handed_over() {
    let scratch = Scratch::new();
    let listed = scratch.0.path().join("listed");
    fs::create_dir(&listed).unwrap();
    fs::write(listed.join("c#"), "x\n").unwrap();
    let _viewer = view(&scratch, "y9", &listed, &[]);
    scratch.ok(
        "y9",
        "view.goto",
        json!({"target": "link", "direction": "next"}),
    );
    scratch.yank("y9", "link");
    let wanted = fs::canonicalize(listed.join("c#")).unwrap();
    assert_eq!(scratch.handed(), wanted.to_str().unwrap().as_bytes());
}

#[test]
fn the_link_to_a_file_below_a_directory_with_a_colon_is_handed_over_as_its_path() {
    let scratch = Scratch::new();
    let project = scratch.0.path().join("project");
    let files = ["https:/evil.example/x.md", "mailto:x.md/y.md", "C:/z.md"];
    for file in files {
        fs::create_dir_all(project.join(file).parent().unwrap()).unwrap();
        fs::write(project.join(file), "x\n").unwrap();
    }
    fs::create_dir(project.join(".git")).unwrap();
    fs::write(project.join("notes.md"), "See x.md, y.md and z.md.\n").unwrap();
    let _viewer = view(&scratch, "y10", &project.join("notes.md"), &[]);
    let give_up = Instant::now() + TIMEOUT;
    while scratch.ok("y10", "doc.links", json!({}))["complete"] != true {
        assert!(Instant::now() < give_up, "the implicit links never came");
        std::thread::sleep(Duration::from_millis(10));
    }
    for file in files {
        scratch.ok(
            "y10",
            "view.goto",
            json!({"target": "link", "direction": "next"}),
        );
        scratch.yank("y10", "link");
        let wanted = fs::canonicalize(project.join(file)).unwrap();
        assert_eq!(scratch.handed(), wanted.to_str().unwrap().as_bytes());
        fs::remove_file(scratch.out()).unwrap();
    }
}
