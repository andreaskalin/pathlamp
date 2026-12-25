//! Paths on Windows are shown, copied and reported as people write them,
//! `C:\work\a.md`, and not in the extended form of the standard library,
//! `\\?\C:\work\a.md`; only a file the plain form does not name keeps
//! that. On the built binary. These tests only exist on Windows, and run
//! on the Windows CI job. The path an editor gets is in
//! `windows_programs`.
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Screen};
use pseudo_console::{DEADLINE, PATHLAMP, in_the_harness, plain, start, type_keys, wait};
use serde_json::{Value, json};

/// Where the stand-in for the clipboard writes what it is given.
const CLIPBOARD: &str = "PATHS_TEST_CLIPBOARD";

const TEXT: &str = "# Title\n\nthe text, and [more](other.md)\n";

/// A directory with `doc.md`, which links to `other.md` beside it.
struct Desk {
    dir: PathBuf,
    document: PathBuf,
    _temp: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-paths-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::write(dir.join("other.md"), "# Other\n").unwrap();
        let document = dir.join("doc.md");
        fs::write(&document, TEXT).unwrap();
        Desk {
            dir,
            document,
            _temp: temp,
        }
    }

    /// A file `name` in a directory whose path has more than 260
    /// characters; the path of the file, in the extended form.
    fn long(&self, name: &str) -> String {
        let mut dir = fs::canonicalize(&self.dir).unwrap();
        for _ in 0..5 {
            dir.push("d".repeat(60));
        }
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        fs::write(&file, TEXT).unwrap();
        let file = file.to_str().unwrap().to_owned();
        assert!(file.starts_with(r"\\?\") && file.len() > 260, "{file}");
        file
    }
}

/// `command`'s output, given `input`, within the deadline.
fn output_of(mut command: Command, input: String) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
        drop(stdin);
        sender.send(child.wait_with_output())
    });
    receiver
        .recv_timeout(DEADLINE)
        .expect("the command did not end in time")
        .unwrap()
}

/// The results of `requests`, run one after the other in one fresh core.
#[track_caller]
fn run(requests: &[(&str, Value)]) -> Vec<Value> {
    let input: String = requests
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            format!("{request}\n")
        })
        .collect();
    // Never the configuration of the machine that runs the tests.
    let appdata = tempfile::tempdir().unwrap();
    let mut command = Command::new(PATHLAMP);
    command
        .args(["run", "--batch"])
        .env("APPDATA", appdata.path());
    let output = output_of(command, input);
    let text = String::from_utf8(output.stdout).unwrap();
    let answers: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    requests
        .iter()
        .enumerate()
        .map(|(id, request)| {
            let answer = answers.iter().find(|answer| answer["id"] == id);
            answer
                .and_then(|answer| answer.get("result"))
                .unwrap_or_else(|| panic!("no result of {request:?}: {text}"))
                .clone()
        })
        .collect()
}

/// The paths of the open documents in a `doc.list` result.
fn paths_of(list: &Value) -> Vec<&str> {
    list["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|document| document["path"].as_str().unwrap())
        .collect()
}

/// The start of the document is on the screen, under the bar, and the
/// status line, which is drawn last.
fn opened(screen: &Screen) -> bool {
    let rows = screen.rows();
    rows[1] == "# Title"
        && screen.contains("the text")
        && rows.last().is_some_and(|row| row.trim_end().ends_with('%'))
}

// The viewer.

#[test]
fn the_bar_and_the_status_line_show_the_plain_path() {
    let desk = Desk::new();
    let terminal = start(&[desk.document.to_str().unwrap()], &[], None);
    let screen = wait(&terminal, "the document", opened);
    let plain = plain(&desk.document);

    // The bar: the drive's root, then each name of the path.
    let (drive, names) = plain.split_at(3);
    let mut bar = vec![drive];
    bar.extend(names.split('\\'));
    let bar = bar.join(" \u{203a} ");
    let rows = screen.rows();
    assert!(
        rows[0].trim_start().starts_with(&bar),
        "no `{bar}` at the top:\n{screen}"
    );
    assert!(
        rows.last().unwrap().trim_start().starts_with(&plain),
        "no `{plain}` in the status line:\n{screen}"
    );
    assert!(!screen.contains(r"\\?\"), "{screen}");
    type_keys(&terminal, "q");
}

/// `method` in the viewer's session, over its control pipe.
#[track_caller]
fn ctl(session: &str, args: &[&str]) -> Value {
    let mut command = Command::new(PATHLAMP);
    command.args(["ctl", "--session", session]).args(args);
    let output = output_of(command, String::new());
    assert!(output.status.success(), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// What `sel.yank target=<target>` puts on the clipboard, for which the
/// file `clipboard` stands in.
#[track_caller]
fn copied(session: &str, target: &str, clipboard: &Path) -> String {
    let _ = fs::remove_file(clipboard);
    ctl(session, &["sel.yank", &format!("target={target}")]);
    let started = Instant::now();
    loop {
        if let Ok(text) = fs::read_to_string(clipboard) {
            return text;
        }
        assert!(started.elapsed() < DEADLINE, "nothing was copied");
        thread::sleep(Duration::from_millis(20));
    }
}

/// The viewer on `desk`'s document in `session`, with [`child_clipboard`]
/// for the clipboard.
#[track_caller]
fn view_with_clipboard(desk: &Desk, session: &str, clipboard: &Path) -> Harness {
    let executable = std::env::current_exe().unwrap();
    let executable = executable.to_str().unwrap();
    assert!(
        !executable.contains(char::is_whitespace),
        "the program is cut at spaces: {executable}"
    );
    let config = desk.dir.join("config.toml");
    fs::write(
        &config,
        format!(
            "clipboard = 'command:{executable} child_clipboard --exact --ignored --nocapture'\n"
        ),
    )
    .unwrap();
    let args = [
        "--config",
        config.to_str().unwrap(),
        "--session",
        session,
        desk.document.to_str().unwrap(),
    ];
    let env = [(CLIPBOARD, clipboard.to_str().unwrap())];
    let terminal = start(&args, &env, None);
    wait(&terminal, "the document", opened);
    terminal
}

#[test]
fn the_viewer_reports_and_copies_the_plain_path() {
    let desk = Desk::new();
    let session = format!("cl-paths-{}", std::process::id());
    let clipboard = desk.dir.join("clipboard.txt");
    let terminal = view_with_clipboard(&desk, &session, &clipboard);
    let document = plain(&desk.document);

    assert_eq!(ctl(&session, &["doc.info"])["path"], document.as_str());
    assert_eq!(
        copied(&session, "location", &clipboard),
        format!("{document}:1")
    );
    ctl(&session, &["view.goto", "target=link", "direction=next"]);
    assert_eq!(
        copied(&session, "link", &clipboard),
        plain(&desk.dir.join("other.md"))
    );
    type_keys(&terminal, "q");
}

#[test]
fn a_file_with_a_long_path_is_shown() {
    let desk = Desk::new();
    let long = desk.long("doc.md");
    for typed in [long.as_str(), long.strip_prefix(r"\\?\").unwrap()] {
        let terminal = start(&[typed], &[], None);
        wait(&terminal, "the document", opened);
        type_keys(&terminal, "q");
    }
}

// The commands.

#[test]
fn a_document_is_one_however_its_path_is_written() {
    let desk = Desk::new();
    let plain = plain(&desk.document);
    let (dir, name) = plain.rsplit_once('\\').unwrap();
    let spellings = [
        plain.clone(),
        format!(r"\\?\{plain}"),
        plain.replace('\\', "/"),
        plain.to_uppercase(),
        format!(r"{dir}\.\{name}"),
        desk.document.to_str().unwrap().to_owned(),
    ];
    let mut requests: Vec<(&str, Value)> = Vec::new();
    for spelling in &spellings {
        requests.push(("doc.open", json!({"path": spelling})));
        requests.push(("doc.info", json!({"path": spelling})));
    }
    requests.push(("doc.list", json!({})));
    let results = run(&requests);
    let (list, infos) = results.split_last().unwrap();
    for (info, request) in infos.iter().zip(&requests) {
        assert_eq!(info["path"], plain.as_str(), "{request:?}");
    }
    assert_eq!(paths_of(list), [plain.as_str()]);
}

#[test]
fn a_file_only_the_extended_form_names_opens_and_is_one_document_too() {
    let desk = Desk::new();
    let long = desk.long("doc.md");
    // Without the prefix Windows may take this one for a device.
    let device = format!(r"\\?\{}\aux.md", plain(&desk.dir));
    fs::write(&device, TEXT).unwrap();
    let requests = [
        ("doc.open", json!({"path": long})),
        (
            "doc.open",
            json!({"path": long.strip_prefix(r"\\?\").unwrap()}),
        ),
        ("doc.open", json!({"path": device})),
        ("doc.info", json!({"path": device})),
        ("doc.list", json!({})),
    ];
    let results = run(&requests);
    for (result, path) in results.iter().zip([&long, &long, &device, &device]) {
        assert_eq!(result["path"], path.as_str());
        assert_eq!(result["kind"], "markdown");
    }
    let mut open = paths_of(&results[4]);
    open.sort_unstable();
    let mut expected = [long.as_str(), device.as_str()];
    expected.sort_unstable();
    assert_eq!(open, expected);
}

/// The project's path is plain and the file's is not: the file is in the
/// project all the same.
#[test]
fn a_file_that_keeps_the_extended_form_is_inside_its_project() {
    let desk = Desk::new();
    fs::create_dir(desk.dir.join(".git")).unwrap();
    let long = desk.long("doc.md");
    let root = plain(&desk.dir);
    let target = long
        .strip_prefix(&format!(r"\\?\{root}\"))
        .unwrap()
        .replace('\\', "/");
    let from = plain(&desk.document);
    let results = run(&[
        ("fs.root", json!({"path": from})),
        ("fs.resolve", json!({"target": target, "from": from})),
        (
            "fs.resolve",
            json!({"target": "../outside.md", "from": from}),
        ),
    ]);
    assert_eq!(results[0]["root"], root.as_str());
    assert_eq!(results[1]["exists"], true, "{}", results[1]);
    assert_eq!(results[1]["outside_root"], false, "{}", results[1]);
    assert_eq!(results[2]["outside_root"], true, "{}", results[2]);
}

// The children.

/// The clipboard: writes down its standard input, whole once the file is
/// there.
#[test]
#[ignore = "a child of the tests above"]
fn child_clipboard() {
    let Some(out) = std::env::var_os(CLIPBOARD).map(PathBuf::from) else {
        return;
    };
    if !in_the_harness() {
        return;
    }
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let part = out.with_extension("part");
    fs::write(&part, text).unwrap();
    fs::rename(part, out).unwrap();
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
