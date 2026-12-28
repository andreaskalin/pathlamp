//! Terminal queries, end to end: the real binary in a PTY, the test
//! standing in for the terminal that answers (or does not), and
//! `term.caps` read over the viewer's control socket.

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pathlamp_platform::ipc::Stream;
use pathlamp_ptytest::{Harness, Options, Screen, Size};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(10);
const SIZE: Size = Size { cols: 80, rows: 24 };

/// What the viewer sends just before its first frame begins with DA2,
/// XTVERSION, the kitty keyboard flags, DECRQM 2026, the background
/// colour (OSC 11) and that of the text (OSC 10). What it asks about pictures comes after them, and
/// DA1 ([`FENCE`]) last.
const BATCH: &[u8] = b"\x1b[>c\x1b[>0q\x1b[?u\x1b[?2026$p\x1b]11;?\x1b\\\x1b]10;?\x1b\\";

/// DA1, the end of the batch.
const FENCE: &[u8] = b"\x1b[c";

/// The replies of a terminal with OSC 52 (DA1 52) and synchronised
/// output (mode 2026 reset, so supported).
const DA1: &[u8] = b"\x1b[?62;52c";
const DA2: &[u8] = b"\x1b[>1;4000;29c";
const VERSION: &[u8] = b"\x1bP>|kitty(0.35.2)\x1b\\";
const SYNC: &[u8] = b"\x1b[?2026;2$y";
/// The colours of the background and of the text.
const DARK_BACKGROUND: &[u8] = b"\x1b]11;rgb:1e1e/1e1e/2e2e\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\";
const LIGHT_BACKGROUND: &[u8] = b"\x1b]11;rgb:efef/f1f1/f5f5\x1b\\\x1b]10;rgb:cdcd/d6d6/f4f4\x1b\\";

/// How a graphics query begins, and every other graphics sequence.
const GRAPHICS: &[u8] = b"\x1b_G";
/// The query for the size of a cell in pixels.
const CELL_SIZE: &[u8] = b"\x1b[16t";
/// Cells 9 pixels wide and 20 high: the height comes first.
const CELL_SIZE_REPLY: &[u8] = b"\x1b[6;20;9t";

fn pathlamp() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_pathlamp"))
}

fn file() -> PathBuf {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../prompt.md"))
        .canonicalize()
        .unwrap()
}

fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::yield_now();
    }
}

/// The version number in a version reply: `0.35.2` in `kitty(0.35.2)`.
fn version_number(reply: &[u8]) -> &str {
    let text = std::str::from_utf8(reply).unwrap();
    let start = text.find('(').unwrap() + 1;
    let end = text.find(')').unwrap();
    &text[start..end]
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// A private runtime directory, removed on drop.
struct RuntimeDir(tempfile::TempDir);

impl RuntimeDir {
    fn new() -> RuntimeDir {
        let dir = tempfile::Builder::new()
            .prefix("cl-qry-")
            .tempdir()
            .unwrap();
        RuntimeDir(dir)
    }
}

/// The viewer on `prompt.md` with `args`, listening as session `q`, as
/// the direct child of the PTY (`exec` under `sh`, which sets the
/// runtime directory the harness does not); once its first frame is up.
fn view(runtime: &RuntimeDir, args: &str) -> Harness {
    view_file(runtime, args, &file())
}

fn view_file(runtime: &RuntimeDir, args: &str, file: &Path) -> Harness {
    view_in(runtime, args, file, shell())
}

/// [`view_file`] in the terminal and environment of `options`.
fn view_in(runtime: &RuntimeDir, args: &str, file: &Path, options: Options) -> Harness {
    let line = format!(
        "XDG_RUNTIME_DIR='{}' exec '{}' {args} --session q '{}'",
        runtime.0.path().display(),
        pathlamp().display(),
        file.display()
    );
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &line], SIZE, options).unwrap();
    harness.wait_for(first_frame, TIMEOUT).unwrap();
    harness
}

/// `sh` is not pathlamp: it gets no `--no-query`.
fn shell() -> Options {
    Options {
        no_query: false,
        ..Options::default()
    }
}

fn first_frame(screen: &Screen) -> bool {
    !screen.rows().last().unwrap().is_empty()
}

/// Waits for the query batch, as a terminal would receive it.
fn wait_for_batch(harness: &Harness) {
    harness
        .wait_for_output(|bytes| batch_of(bytes).is_some(), TIMEOUT)
        .unwrap();
}

/// The query batch in what the viewer wrote, once all of it is there.
fn batch_of(output: &[u8]) -> Option<&[u8]> {
    let batch = &output[find(output, BATCH)?..];
    let fence = find(batch, FENCE)?;
    Some(&batch[..fence + FENCE.len()])
}

/// A raw JSON-RPC client of the viewer's socket.
struct Client {
    reader: BufReader<Stream>,
    writer: Stream,
}

fn connect(runtime: &RuntimeDir) -> Client {
    let socket = runtime.0.path().join("pathlamp").join("q.sock");
    let stream = until("the socket", || Stream::connect(&socket).ok());
    Client {
        reader: BufReader::new(stream.try_clone().unwrap()),
        writer: stream,
    }
}

impl Client {
    fn call(&mut self, method: &str) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {}});
        writeln!(self.writer, "{request}").unwrap();
        self.writer.flush().unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        let response: Value = serde_json::from_str(&line).unwrap();
        assert!(response.get("error").is_none(), "{method}: {response}");
        response["result"].clone()
    }

    /// `term.caps` once the batch is in `state`.
    fn caps_when(&mut self, state: &str) -> Value {
        until(&format!("the query state {state}"), || {
            let caps = self.call("term.caps");
            (caps["query"]["state"] == state).then_some(caps)
        })
    }
}

/// `term.caps` from `pathlamp run`, in the environment the harness
/// gives its child: the capabilities from the environment alone.
fn caps_from_the_environment() -> Value {
    let output = common::command(pathlamp())
        .args(["run", "term.caps"])
        .env_clear()
        .envs([
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("LANG", "C.UTF-8"),
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn quit(harness: &Harness) {
    harness.send_keys("q").unwrap();
    assert_eq!(harness.wait_exit(TIMEOUT).unwrap().exit_code(), 0);
}

/// Before the frame, which starts by erasing the screen, so that what a
/// terminal prints of a question it does not know is erased with it.
#[test]
fn the_batch_goes_out_once_before_the_first_frame() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "");
    let output = harness
        .wait_for_output(|bytes| batch_of(bytes).is_some(), TIMEOUT)
        .unwrap();
    let batch = find(&output, BATCH).unwrap();
    let end = batch + batch_of(&output).unwrap().len();
    let frame = find(&output, b"\x1b[2J").unwrap();
    assert!(end <= frame, "the batch goes out before the first frame");
    quit(&harness);
    let output = harness.output();
    assert_eq!(find(&output[batch + 1..], BATCH), None, "sent once");
}

#[test]
fn a_terminal_that_answers_nothing_gets_its_first_frame_without_waiting() {
    let runtime = RuntimeDir::new();
    // The frame is waited for much shorter than the replies are.
    let harness = view(&runtime, "--query-timeout 60000");
    let output = harness.output();
    let batch = batch_of(&output).expect("asked by the time the first frame is up");
    let end = find(&output, BATCH).unwrap() + batch.len();
    let frame = find(&output, b"\x1b[2J").unwrap();
    assert!(end <= frame, "asked before the first frame");
    let caps = connect(&runtime).call("term.caps");
    assert_eq!(caps["query"]["state"], "pending", "{caps}");
}

#[test]
fn a_reply_that_mode_2026_is_known_synchronises_the_frames_after_it() {
    const BEGIN: &[u8] = b"\x1b[?2026h";
    const END: &[u8] = b"\x1b[?2026l";
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    assert!(!contains(&harness.output(), BEGIN), "not known yet");

    harness
        .send_raw(&[SYNC, DARK_BACKGROUND, DA1].concat())
        .unwrap();
    let caps = client.caps_when("answered");
    assert_eq!(caps["caps"]["synchronized_output"], true);
    harness.send_keys("j").unwrap();
    let output = harness
        .wait_for_output(|bytes| contains(bytes, END), TIMEOUT)
        .unwrap();
    let begin = find(&output, BEGIN).expect("the frame is opened");
    assert!(begin < find(&output, END).unwrap());
    quit(&harness);
}

#[test]
fn the_reply_to_da1_upgrades_the_caps_before_the_deadline() {
    let runtime = RuntimeDir::new();
    // A deadline far off: the upgrade comes from the reply, not from
    // the deadline, however loaded the machine.
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    let before = client.call("term.caps");
    assert_eq!(before["caps"]["osc52"], false);
    wait_for_batch(&harness);

    harness.send_raw(&[DA1, DARK_BACKGROUND].concat()).unwrap();
    let after = client.caps_when("answered");
    assert_eq!(after["caps"]["osc52"], true);
    assert_eq!(after["sources"]["osc52"], "query");
    assert_eq!(after["query"]["primary_attributes"], json!([62, 52]));
    quit(&harness);
}

#[test]
fn with_no_reply_the_caps_stay_as_the_environment_made_them() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 200");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    let after = client.caps_when("timed_out");
    let environment = caps_from_the_environment();
    assert_eq!(after["caps"], environment["caps"]);
    assert_eq!(after["sources"], environment["sources"]);
    quit(&harness);
}

#[test]
fn replies_fed_one_byte_at_a_time_are_parsed_whole() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    let start = client.call("view.info");
    wait_for_batch(&harness);

    let replies = [DA2, VERSION, SYNC, LIGHT_BACKGROUND, DA1].concat();
    harness.send_bytewise(&replies).unwrap();
    let after = client.caps_when("answered");
    assert_eq!(after["query"]["secondary_attributes"], json!([1, 4000, 29]));
    assert_eq!(after["query"]["version"], "kitty(0.35.2)");
    assert_eq!(after["query"]["modes"], json!({"2026": 2}));
    assert_eq!(after["caps"]["synchronized_output"], true);
    assert_eq!(after["sources"]["synchronized_output"], "query");
    assert_eq!(after["caps"]["osc52"], true);
    assert_eq!(after["caps"]["background"], "light");
    assert_eq!(client.call("view.info"), start, "no reply was a key");
    quit(&harness);
}

#[test]
fn a_reply_after_the_deadline_is_discarded_and_never_a_key() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 100");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    client.caps_when("timed_out");
    // Away from the top, so that a `k` typed by a reply would show.
    // (the first two lines only walk the cursor to the scroll margin)
    harness.send_keys("jjjjjjj").unwrap();
    let start = until("five lines down", || {
        let info = client.call("view.info");
        (info["top"] == 5).then_some(info)
    });

    // Late replies, and then one real key to know they were read: had
    // any reply been typed (`k`, `i`, `t`, digits as a count...), the
    // view would not be exactly one line further down.
    for reply in [VERSION, DA1, DA2] {
        harness.send_raw(reply).unwrap();
    }
    harness.send_keys("j").unwrap();
    let moved = until("the j key", || {
        let info = client.call("view.info");
        (info != start).then_some(info)
    });
    assert_eq!(moved["top"], 6, "{moved}");
    // The status row shows the path of the file, which depends on where
    // the checkout is, so it is checked for the version number only the
    // late reply holds, never for a word of the path.
    let version = version_number(VERSION);
    assert!(
        !harness.screen().rows().last().unwrap().contains(version),
        "{}",
        harness.screen()
    );

    let caps = client.call("term.caps");
    assert_eq!(caps["query"]["state"], "timed_out");
    assert_eq!(caps["query"]["primary_attributes"], Value::Null);
    assert_eq!(caps["query"]["version"], Value::Null);
    assert_eq!(caps["caps"]["osc52"], false);
    quit(&harness);
}

#[test]
fn no_query_sends_no_query_bytes() {
    let harness = Harness::spawn(
        pathlamp(),
        &["--no-socket", file().to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    harness.wait_for(first_frame, TIMEOUT).unwrap();
    quit(&harness);
    let output = harness.output();
    for query in [
        &b"\x1b[c"[..],
        b"\x1b[>c",
        b"\x1b[>0q",
        b"\x1b[?u",
        b"\x1b[?2026$p",
        b"\x1b]10;?",
        b"\x1b]11;?",
        GRAPHICS,
        CELL_SIZE,
    ] {
        assert!(!contains(&output, query), "{query:?} in {output:?}");
    }
}

/// pathlamp on `prompt.md` with `args` under `sh`, which then reads one
/// line and shows what it got: anything pathlamp left unread shows.
fn view_then_read_a_line(args: &str) -> Harness {
    let script = format!(
        "'{}' {args} --no-socket '{}'; printf 'after\\n'; IFS= read -r line; printf 'got[%s]\\n' \"$line\"",
        pathlamp().display(),
        file().display()
    );
    let harness = Harness::spawn(Path::new("/bin/sh"), &["-c", &script], SIZE, shell()).unwrap();
    harness.wait_for(first_frame, TIMEOUT).unwrap();
    harness
}

fn the_shell_read(harness: &Harness) -> String {
    // A row that is the word alone: the viewer's status line may hold
    // it too, in the path of a checkout such as `reask-after-indexing`.
    harness
        .wait_for(|s| s.rows().iter().any(|row| row == "after"), TIMEOUT)
        .unwrap();
    harness.send_keys("ok\r").unwrap();
    let screen = harness.wait_for(|s| s.contains("got["), TIMEOUT).unwrap();
    screen
        .rows()
        .iter()
        .find(|row| row.contains("got["))
        .unwrap()
        .clone()
}

#[test]
fn input_sent_just_before_quitting_never_reaches_the_shell() {
    let harness = view_then_read_a_line("--no-query");
    harness.send_keys("q").unwrap();
    harness.send_keys("LEAK").unwrap();
    assert_eq!(the_shell_read(&harness), "got[ok]");
}

#[test]
fn a_reply_still_on_its_way_at_quit_is_waited_for_and_swallowed() {
    let harness = view_then_read_a_line("--query-timeout 60000");
    wait_for_batch(&harness);
    harness.send_keys("q").unwrap();
    // A slow link: the reply trickles in after the quit key.
    harness
        .send_bytewise(&[DA2, DARK_BACKGROUND, DA1].concat())
        .unwrap();
    assert_eq!(the_shell_read(&harness), "got[ok]");
}

#[test]
fn the_linux_console_is_not_asked() {
    let options = Options {
        term: "linux".into(),
        no_query: false,
        ..Options::default()
    };
    let harness = Harness::spawn(
        pathlamp(),
        &["--no-socket", file().to_str().unwrap()],
        SIZE,
        options,
    )
    .unwrap();
    harness.wait_for(first_frame, TIMEOUT).unwrap();
    quit(&harness);
    let output = harness.output();
    assert!(!contains(&output, b"$p"), "{output:?}");
    assert!(!contains(&output, b"\x1b[c"), "{output:?}");
}

#[test]
fn a_reply_trickling_in_just_after_quit_is_swallowed_not_echoed() {
    // No batch to wait for: the reply is a late one from an earlier
    // batch, still arriving over a slow link as pathlamp quits.
    let harness = view_then_read_a_line("--no-query");
    harness.send_keys("q").unwrap();
    harness.send_bytewise(DA1).unwrap();
    assert_eq!(the_shell_read(&harness), "got[ok]");
    assert!(!harness.screen().contains("62;52"), "{}", harness.screen());
}

/// A document whose heading is drawn in the theme's colour for it: cyan
/// in the `dark` theme, blue in the `light` one.
fn headed(runtime: &RuntimeDir) -> PathBuf {
    let path = runtime.0.path().join("headed.md");
    let text = "# Title\n\nSome text.\n".to_owned() + &"more\n\n".repeat(60);
    fs::write(&path, text).unwrap();
    path
}

/// The bytes the viewer wrote, as text.
fn written(harness: &Harness) -> String {
    String::from_utf8_lossy(&harness.output()).into_owned()
}

/// The SGR foreground of the first-level heading in each built-in
/// theme (a named colour, written as `30`–`37`).
struct Themes {
    dark: &'static str,
    light: &'static str,
}

const THEMES: Themes = Themes {
    dark: "\x1b[1;4;36m",
    light: "\x1b[1;4;34m",
};

/// Whether the viewer drew the heading `# Title` in the SGR colour
/// `colour`: it is set within the few sequences before the text.
fn title_drawn_in(output: &str, colour: &str) -> bool {
    output.match_indices("# Title").any(|(at, _)| {
        let start = at.saturating_sub(24);
        output[..at]
            .get(start..)
            .is_some_and(|before| before.contains(colour))
    })
}

#[test]
fn a_dark_background_reply_selects_the_dark_theme() {
    let runtime = RuntimeDir::new();
    let harness = view_file(&runtime, "--query-timeout 60000", &headed(&runtime));
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    harness.send_raw(&[DARK_BACKGROUND, DA1].concat()).unwrap();
    let caps = client.caps_when("answered");
    assert_eq!(caps["caps"]["background"], "dark");
    assert_eq!(caps["sources"]["background"], "query");
    assert!(title_drawn_in(&written(&harness), THEMES.dark));
    assert!(!title_drawn_in(&written(&harness), THEMES.light));
    quit(&harness);
}

#[test]
fn a_light_background_reply_selects_the_light_theme() {
    let runtime = RuntimeDir::new();
    let harness = view_file(&runtime, "--query-timeout 60000", &headed(&runtime));
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    harness.send_raw(&[LIGHT_BACKGROUND, DA1].concat()).unwrap();
    let caps = client.caps_when("answered");
    assert_eq!(caps["caps"]["background"], "light");
    assert_eq!(caps["sources"]["background"], "query");
    // The light theme is drawn after the reply, over the dark first frame.
    harness
        .wait_for_output(
            |bytes| title_drawn_in(&String::from_utf8_lossy(bytes), THEMES.light),
            TIMEOUT,
        )
        .unwrap();
    quit(&harness);
}

#[test]
fn no_background_reply_within_the_deadline_falls_back_to_dark() {
    let runtime = RuntimeDir::new();
    let harness = view_file(&runtime, "--query-timeout 200", &headed(&runtime));
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    // DA1 is answered, OSC 11 never is: some terminals do not.
    harness.send_raw(DA1).unwrap();
    let caps = client.caps_when("timed_out");
    assert_eq!(caps["caps"]["background"], "dark");
    assert_eq!(caps["sources"]["background"], "default");
    assert!(!title_drawn_in(&written(&harness), THEMES.light));
    quit(&harness);
}

#[test]
fn a_background_reply_after_the_deadline_changes_nothing() {
    let runtime = RuntimeDir::new();
    let harness = view_file(&runtime, "--query-timeout 100", &headed(&runtime));
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    client.caps_when("timed_out");
    harness.send_raw(LIGHT_BACKGROUND).unwrap();
    harness.send_keys("jjj").unwrap();
    until("the j key", || {
        (client.call("view.info")["top"] == 1).then_some(())
    });
    assert_eq!(client.call("term.caps")["caps"]["background"], "dark");
    assert!(!title_drawn_in(&written(&harness), THEMES.light));
    quit(&harness);
}

#[test]
fn the_background_flag_beats_a_reply() {
    let runtime = RuntimeDir::new();
    let harness = view_file(
        &runtime,
        "--background=light --query-timeout 60000",
        &headed(&runtime),
    );
    let mut client = connect(&runtime);
    assert_eq!(client.call("term.caps")["caps"]["background"], "light");
    wait_for_batch(&harness);
    harness.send_raw(&[DARK_BACKGROUND, DA1].concat()).unwrap();
    let caps = client.caps_when("answered");
    assert_eq!(caps["caps"]["background"], "light");
    assert_eq!(caps["sources"]["background"], "override");
    // Light from the first frame, and never dark.
    let output = written(&harness);
    assert!(title_drawn_in(&output, THEMES.light));
    assert!(!title_drawn_in(&output, THEMES.dark));
    quit(&harness);
}

#[test]
fn no_query_is_dark_and_asks_nothing() {
    let runtime = RuntimeDir::new();
    let harness = Harness::spawn(
        pathlamp(),
        &["--no-socket", headed(&runtime).to_str().unwrap()],
        SIZE,
        Options::default(),
    )
    .unwrap();
    harness.wait_for(first_frame, TIMEOUT).unwrap();
    quit(&harness);
    let output = written(&harness);
    assert!(title_drawn_in(&output, THEMES.dark));
    assert!(!contains(output.as_bytes(), b"\x1b]11;?"));
}

/// How often `needle` is in `haystack`.
fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|window| *window == needle)
        .count()
}

/// What a terminal says to the graphics query in `batch`, under the id
/// it was asked with. Without such a query, under some id.
fn graphics_reply(batch: &[u8], message: &str) -> Vec<u8> {
    let id = find(batch, GRAPHICS)
        .map(|at| String::from_utf8_lossy(&batch[at + GRAPHICS.len()..]).into_owned())
        .and_then(|query| {
            let control = query.split([';', '\x1b']).next()?.to_owned();
            control
                .split(',')
                .find_map(|pair| pair.strip_prefix("i=").map(str::to_owned))
        })
        .unwrap_or_else(|| "31".to_owned());
    format!("\x1b_Gi={id};{message}\x1b\\").into_bytes()
}

/// The images, their source, the cell size and its source.
fn pictures(caps: &Value) -> Value {
    json!([
        caps["caps"]["images"],
        caps["sources"]["images"],
        caps["caps"]["cell_size"],
        caps["sources"]["cell_size"],
    ])
}

#[test]
fn a_terminal_that_answers_both_questions_about_pictures_shows_them() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    let batch = batch_of(&harness.output()).unwrap().to_vec();
    assert_eq!(count(&batch, GRAPHICS), 1, "{batch:?}");
    assert_eq!(count(&batch, CELL_SIZE), 1, "{batch:?}");
    // The first frame is up, and has waited for nothing.
    assert_eq!(
        pictures(&client.call("term.caps")),
        json!(["none", "default", null, "default"])
    );
    let start = client.call("view.info");

    let ok = graphics_reply(&batch, "OK");
    let replies = [&ok, CELL_SIZE_REPLY, DA1, DARK_BACKGROUND].concat();
    harness.send_bytewise(&replies).unwrap();
    let caps = client.caps_when("answered");
    assert_eq!(
        pictures(&caps),
        json!(["kitty", "query", {"width": 9, "height": 20}, "query"])
    );
    assert_eq!(client.call("view.info"), start, "no reply was a key");
    quit(&harness);
}

#[test]
fn a_terminal_that_leaves_out_one_answer_or_is_late_or_says_no_shows_no_pictures() {
    let known = json!({"width": 9, "height": 20});
    /// What is sent, given the batch: the background colour comes last,
    /// and is waited for, so that all of it has been read by then.
    type Answers = fn(&[u8]) -> Vec<u8>;
    let cases: [(&str, Answers, Value); 7] = [
        ("neither", |_| DA1.to_vec(), Value::Null),
        (
            "no cell size",
            |batch| [&graphics_reply(batch, "OK"), DA1].concat(),
            Value::Null,
        ),
        (
            "no graphics",
            |_| [CELL_SIZE_REPLY, DA1].concat(),
            known.clone(),
        ),
        (
            "an error",
            |batch| {
                let error = graphics_reply(batch, "EINVAL:not here");
                [&error, CELL_SIZE_REPLY, DA1].concat()
            },
            known.clone(),
        ),
        (
            "graphics late",
            |batch| [CELL_SIZE_REPLY, DA1, &graphics_reply(batch, "OK")].concat(),
            known,
        ),
        (
            "cell size late",
            |batch| [&graphics_reply(batch, "OK"), DA1, CELL_SIZE_REPLY].concat(),
            Value::Null,
        ),
        (
            "cells of no height",
            |batch| [&graphics_reply(batch, "OK"), &b"\x1b[6;0;9t"[..], DA1].concat(),
            Value::Null,
        ),
    ];
    for (name, answers, size) in cases {
        let runtime = RuntimeDir::new();
        let harness = view(&runtime, "--query-timeout 60000");
        let mut client = connect(&runtime);
        wait_for_batch(&harness);
        let start = client.call("view.info");
        let batch = batch_of(&harness.output()).unwrap().to_vec();
        harness
            .send_raw(&[&answers(&batch), DARK_BACKGROUND].concat())
            .unwrap();
        let caps = client.caps_when("answered");
        let source = if size.is_null() { "default" } else { "query" };
        assert_eq!(
            pictures(&caps),
            json!(["none", "default", size, source]),
            "{name}"
        );
        assert_eq!(
            client.call("view.info"),
            start,
            "{name}: no reply was a key"
        );
        quit(&harness);
    }
}

/// tmux takes a graphics sequence for a title, and says so in `TMUX`,
/// or over ssh in `TERM` alone; GNU screen as well.
#[test]
fn in_tmux_and_screen_nothing_is_written_about_pictures() {
    let tmux = ("TMUX", "/nonexistent/tmux-1000/default,1,0");
    let zellij = ("ZELLIJ", "0");
    /// `TERM`, the variables beside it, and how often each is asked.
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], usize);
    let cases: [Case; 6] = [
        ("xterm-256color", &[tmux], 0),
        ("xterm-256color", &[tmux, zellij], 0),
        ("tmux-256color", &[], 0),
        ("screen", &[], 0),
        // The control: these are asked.
        ("xterm-256color", &[], 1),
        ("xterm-256color", &[zellij], 1),
    ];
    for (term, vars, times) in cases {
        let runtime = RuntimeDir::new();
        let options = Options {
            term: term.into(),
            env: vars
                .iter()
                .map(|(name, value)| ((*name).into(), (*value).into()))
                .collect(),
            ..shell()
        };
        let harness = view_in(&runtime, "--query-timeout 60000", &file(), options);
        let mut client = connect(&runtime);
        wait_for_batch(&harness);
        harness.send_raw(&[DA1, DARK_BACKGROUND].concat()).unwrap();
        client.caps_when("answered");
        quit(&harness);
        let output = harness.output();
        assert_eq!(count(&output, GRAPHICS), times, "{term} {vars:?}");
        assert_eq!(count(&output, CELL_SIZE), times, "{term} {vars:?}");
    }
}

/// Erases the screen: at the start of every full redraw.
const ERASE: &[u8] = b"\x1b[2J";

/// Resizes the terminal; how much had been written before.
fn resize(harness: &Harness, size: Size) -> usize {
    let written = harness.output().len();
    harness.resize(size).unwrap();
    written
}

/// A changed font size changes how many cells fit, and how large they
/// are.
#[test]
fn after_a_resize_the_viewer_asks_for_the_cell_size_before_it_draws_and_takes_the_answer() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    let batch = batch_of(&harness.output()).unwrap().to_vec();
    let ok = graphics_reply(&batch, "OK");
    harness
        .send_raw(&[&ok, CELL_SIZE_REPLY, DA1, DARK_BACKGROUND].concat())
        .unwrap();
    client.caps_when("answered");

    for (size, reply, cell) in [
        (
            Size { cols: 60, rows: 18 },
            &b"\x1b[6;26;12t"[..],
            json!({"width": 12, "height": 26}),
        ),
        (SIZE, CELL_SIZE_REPLY, json!({"width": 9, "height": 20})),
    ] {
        let before = resize(&harness, size);
        // Asked, and the frame after it.
        let output = harness
            .wait_for_output(
                |bytes| {
                    find(&bytes[before..], CELL_SIZE)
                        .is_some_and(|asked| contains(&bytes[before + asked..], ERASE))
                },
                TIMEOUT,
            )
            .unwrap();
        assert_eq!(count(&output, GRAPHICS), 1, "the cell size alone");
        let start = client.call("view.info");
        harness.send_bytewise(reply).unwrap();
        let caps = until("the new cell size", || {
            let caps = client.call("term.caps");
            (caps["caps"]["cell_size"] == cell).then_some(caps)
        });
        assert_eq!(pictures(&caps), json!(["kitty", "query", cell, "query"]));
        assert_eq!(client.call("view.info"), start, "the reply was no key");
    }
    quit(&harness);
    assert_eq!(count(&harness.output(), CELL_SIZE), 3, "once a resize");
}

#[test]
fn after_a_resize_nothing_is_asked_where_there_are_no_pictures() {
    let runtime = RuntimeDir::new();
    let harness = view(&runtime, "--query-timeout 60000");
    let mut client = connect(&runtime);
    wait_for_batch(&harness);
    harness
        .send_raw(&[CELL_SIZE_REPLY, DA1, DARK_BACKGROUND].concat())
        .unwrap();
    client.caps_when("answered");
    let before = resize(&harness, Size { cols: 60, rows: 18 });
    harness
        .wait_for_output(|bytes| contains(&bytes[before..], ERASE), TIMEOUT)
        .unwrap();
    quit(&harness);
    let output = harness.output();
    assert_eq!(count(&output, CELL_SIZE), 1, "in the batch alone");
    assert_eq!(count(&output, GRAPHICS), 1, "in the batch alone");
}
