//! The external URL policy on the virtual client (`nav.external_open`,
//! `nav.external_command`): what the client does when `view.follow`
//! reports `kind = "external"`, observed through the message line and
//! through a test-only `clip.copy` that records the `text` it is given
//! (`clip.copy` itself is registered by the `pathlamp` binary, so a
//! session of this crate has none of its own). Spawned programs are the
//! black box tests' business (`crates/pathlamp/tests/external_policy.rs`).
//!
//! Decisions the tests pin where the story is silent:
//!
//! * A URL with any control character (`char::is_control`: ESC, BEL, C1,
//!   DEL, CR, LF, NEL) or any bidirectional control (U+061C, U+200E,
//!   U+200F, U+202A to U+202E, U+2066 to U+2069) is *refused* for `copy`:
//!   nothing is copied, and the message line says `refused` and shows the
//!   URL with those characters replaced. A silently altered URL is worse
//!   than a refusal.
//! * `ask` shows a prompt in the status row that holds the URL
//!   sanitised and cut for display, and `y/n`. `y` does what `copy`
//!   does; `n`, `esc` and any other key do nothing and close it. A
//!   second follow while it is open does not stack a second one.
//! * There is no prompt kind for it in `prompt.open`: the confirmation
//!   is the client's own, answered with keys.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const WIDTH: u16 = 80;
const HEIGHT: u16 = 8;
const URL: &str = "https://example.org/page?q=1#top";

thread_local! {
    /// The texts the recording `clip.copy` was given on this thread.
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct Sent {
    bytes: usize,
}

/// A `clip.copy` that records the text and succeeds.
fn recording(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Records the text (a test double).",
        ),
        |params: CopyParams| {
            COPIED.with(|c| c.borrow_mut().push(params.text.clone()));
            Ok::<_, Error>(Sent {
                bytes: params.text.len(),
            })
        },
    )
}

/// A `clip.copy` that refuses every copy, like the policy `off`.
fn refusing(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Refuses (a test double).",
        ),
        |_: CopyParams| {
            Err::<Sent, _>(Error::unavailable(
                "clip.off",
                "copying is off: the clipboard policy is `off`",
            ))
        },
    )
}

/// Takes the texts recorded so far.
fn copied() -> Vec<String> {
    COPIED.with(|c| std::mem::take(&mut *c.borrow_mut()))
}

/// The markdown of a link to `url` whose characters that are not plain
/// printable ASCII are numeric character references, so that any URL
/// can be written.
fn link(url: &str) -> String {
    let mut text = String::from("[x](<");
    for c in url.chars() {
        if c.is_ascii_graphic() || c == ' ' {
            text.push(c);
        } else {
            text.push_str(&format!("&#{};", u32::from(c)));
        }
    }
    text.push_str(">)\n");
    text
}

fn document(text: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-extpol-")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    let mut body = String::from(text);
    for n in 1..=20 {
        body.push_str(&format!("\nparagraph {n}\n"));
    }
    let start = dir.join("start.md");
    std::fs::write(&start, body).unwrap();
    (tmp, start)
}

fn viewing_with(
    extension: fn(&mut Registry) -> Result<(), RegisterError>,
    text: &str,
) -> (EventLoop, tempfile::TempDir) {
    COPIED.with(|c| c.borrow_mut().clear());
    let caps = detect(&|_| None, &Overrides::default()).caps;
    let session = Session::with_extensions(&[pathlamp_tui::register, extension]);
    let size = Size {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    let (tmp, path) = document(text);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    (event_loop, tmp)
}

/// A view of a document with one link, to `url`, and a recording `clip.copy`.
fn viewing(url: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_with(recording, &link(url))
}

fn dispatch(event_loop: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    event_loop
        .sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    // A collected job (the implicit links of a markdown document) is a
    // turn of its own, ahead of the command.
    loop {
        event_loop.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(event_loop: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(event_loop, method, params).unwrap()
}

fn keys(view: &mut EventLoop, keys: &str) {
    ok(view, "keys.feed", json!({ "keys": keys }));
}

fn set(view: &mut EventLoop, name: &str, value: &str) {
    ok(view, "config.set", json!({ "name": name, "value": value }));
}

/// Focuses the first link and follows it with `enter`.
fn follow_with_enter(view: &mut EventLoop) {
    keys(view, "tab");
    keys(view, "enter");
}

fn lines(view: &mut EventLoop) -> Vec<String> {
    serde_json::from_value(ok(view, "view.render", json!({}))["lines"].clone()).unwrap()
}

fn status(view: &mut EventLoop) -> String {
    lines(view).pop().unwrap()
}

/// Whether `c` is a character the message line must never carry.
fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn assert_clean(view: &mut EventLoop) {
    for line in lines(view) {
        assert!(
            !line.chars().any(unsafe_char),
            "an unsafe character in {line:?}"
        );
    }
}

/// URLs that carry a character the policy refuses, with a name each.
const HOSTILE: &[(&str, &str)] = &[
    ("osc", "https://evil.example/a\u{1b}]0;PWNED\u{7}b"),
    ("csi", "https://evil.example/a\u{1b}[31mRED"),
    ("bel", "https://evil.example/a\u{7}b"),
    ("c1 csi", "https://evil.example/\u{9b}31mRED"),
    ("c1 st", "https://evil.example/a\u{9c}b"),
    ("nel", "https://evil.example/a\u{85}b"),
    ("del", "https://evil.example/a\u{7f}b"),
    ("cr", "https://evil.example/a\rb"),
    ("lf", "https://evil.example/a\nb"),
    ("rlo", "https://evil.example/a\u{202e}b"),
    ("isolate", "https://evil.example/a\u{2066}b"),
    ("mark", "https://evil.example/a\u{200f}b"),
    ("mailto", "mailto:a@b.c\u{1b}[2J"),
];

// Acceptance 1: the default policy copies.

#[test]
fn the_default_policy_is_copy() {
    let (mut view, _tmp) = viewing(URL);
    assert_eq!(
        ok(
            &mut view,
            "config.get",
            json!({ "name": "nav.external_open" })
        ),
        json!("copy")
    );
}

#[test]
fn following_an_external_link_with_enter_copies_its_url_and_says_so() {
    let (mut view, _tmp) = viewing(URL);
    follow_with_enter(&mut view);
    assert_eq!(copied(), [URL]);
    assert!(
        status(&mut view).contains(&format!("copied: {URL}")),
        "{}",
        status(&mut view)
    );
}

#[test]
fn view_follow_as_a_command_applies_the_policy_too() {
    let (mut view, _tmp) = viewing(URL);
    keys(&mut view, "tab");
    let result = ok(&mut view, "view.follow", json!({}));
    assert_eq!(result["kind"], "external");
    assert_eq!(copied(), [URL]);
    assert!(status(&mut view).contains(&format!("copied: {URL}")));
}

#[test]
fn following_through_the_hints_copies_the_url_too() {
    let (mut view, _tmp) = viewing(URL);
    keys(&mut view, "f");
    keys(&mut view, "a");
    assert_eq!(copied(), [URL]);
    assert!(status(&mut view).contains(&format!("copied: {URL}")));
}

#[test]
fn a_url_with_spaces_quotes_and_shell_syntax_is_copied_byte_for_byte() {
    let url = "https://e.org/a b \"q\" 'r' $(touch pwned) `id`; x | y & z";
    let (mut view, _tmp) = viewing(url);
    follow_with_enter(&mut view);
    assert_eq!(copied(), [url]);
}

#[test]
fn a_format_string_in_a_url_is_shown_as_it_is() {
    let url = "https://e.org/%s%n{}{0}";
    let (mut view, _tmp) = viewing(url);
    follow_with_enter(&mut view);
    assert_eq!(copied(), [url]);
    assert!(status(&mut view).contains(&format!("copied: {url}")));
}

#[test]
fn a_refused_copy_shows_the_refusal_and_copies_nothing() {
    let (mut view, _tmp) = viewing_with(refusing, &link(URL));
    follow_with_enter(&mut view);
    let row = status(&mut view);
    assert!(row.contains("copying is off"), "{row}");
    assert!(!row.contains("copied:"), "{row}");
}

// Acceptance 2: ask.

#[test]
fn ask_shows_a_prompt_with_the_url_and_copies_nothing_until_answered() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "ask");
    follow_with_enter(&mut view);
    let row = status(&mut view);
    assert!(row.contains(URL), "{row}");
    assert!(row.contains("y/n"), "{row}");
    assert!(!row.contains("copied:"), "{row}");
    assert_eq!(copied(), Vec::<String>::new());
}

#[test]
fn answering_y_to_ask_copies_the_url_as_copy_does() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "ask");
    follow_with_enter(&mut view);
    keys(&mut view, "y");
    assert_eq!(copied(), [URL]);
    let row = status(&mut view);
    assert!(row.contains(&format!("copied: {URL}")), "{row}");
    assert!(!row.contains("y/n"), "{row}");
}

#[test]
fn answering_n_or_esc_to_ask_does_nothing_and_leaves_the_view_where_it_was() {
    for answer in ["n", "esc"] {
        let (mut view, _tmp) = viewing(URL);
        set(&mut view, "nav.external_open", "ask");
        keys(&mut view, "tab");
        let before_rows = lines(&mut view);
        let before_info = ok(&mut view, "doc.info", json!({}));
        keys(&mut view, "enter");
        keys(&mut view, answer);
        assert_eq!(copied(), Vec::<String>::new(), "{answer}");
        let row = status(&mut view);
        assert!(!row.contains("y/n"), "{answer}: {row}");
        assert!(!row.contains("copied:"), "{answer}: {row}");
        assert_eq!(
            ok(&mut view, "doc.info", json!({})),
            before_info,
            "{answer}"
        );
        let rows = lines(&mut view);
        assert_eq!(rows[..rows.len() - 1], before_rows[..before_rows.len() - 1]);
    }
}

#[test]
fn any_other_key_answers_ask_with_no() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "ask");
    follow_with_enter(&mut view);
    keys(&mut view, "x");
    assert_eq!(copied(), Vec::<String>::new());
    assert!(!status(&mut view).contains("y/n"));
}

#[test]
fn a_second_follow_while_the_prompt_is_open_does_not_stack_prompts() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "ask");
    follow_with_enter(&mut view);
    let _ = dispatch(&mut view, "view.follow", json!({}));
    keys(&mut view, "y");
    assert_eq!(copied(), [URL], "one yes answers one prompt");
    assert!(!status(&mut view).contains("y/n"), "no second prompt");
    keys(&mut view, "y");
    assert_eq!(copied(), Vec::<String>::new(), "a stray y is not an answer");
}

#[test]
fn a_very_long_url_is_cut_in_the_prompt_and_copied_whole_on_yes() {
    let url = format!("https://example.org/{}", "long/".repeat(100));
    let (mut view, _tmp) = viewing(&url);
    set(&mut view, "nav.external_open", "ask");
    let height = lines(&mut view).len();
    follow_with_enter(&mut view);
    let shown = lines(&mut view);
    assert_eq!(shown.len(), height, "the prompt is one row");
    let row = shown.last().unwrap();
    assert!(row.chars().count() <= usize::from(WIDTH), "{row}");
    assert!(row.contains("https://example.org/"), "{row}");
    assert!(row.contains("y/n"), "the question is not cut off: {row}");
    keys(&mut view, "y");
    assert_eq!(copied(), [url]);
}

#[test]
fn the_ask_prompt_shows_a_hostile_url_without_its_control_characters() {
    for (name, url) in HOSTILE {
        let (mut view, _tmp) = viewing(url);
        set(&mut view, "nav.external_open", "ask");
        follow_with_enter(&mut view);
        assert_clean(&mut view);
        assert_eq!(copied(), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn answering_y_to_ask_about_a_hostile_url_is_refused_like_copy() {
    for (name, url) in HOSTILE {
        let (mut view, _tmp) = viewing(url);
        set(&mut view, "nav.external_open", "ask");
        follow_with_enter(&mut view);
        keys(&mut view, "y");
        assert_eq!(copied(), Vec::<String>::new(), "{name}");
        assert_clean(&mut view);
        let row = status(&mut view);
        assert!(row.contains("refused"), "{name}: {row}");
    }
}

// Acceptance 3 (command), as far as the virtual client can see it.

#[test]
fn the_command_policy_without_a_command_is_an_error_and_copies_nothing() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "command");
    follow_with_enter(&mut view);
    assert_eq!(copied(), Vec::<String>::new());
    let row = status(&mut view);
    assert!(row.contains("nav.external_command"), "{row}");
    assert!(!row.contains("copied:"), "{row}");
}

#[test]
fn the_command_policy_does_not_touch_the_clipboard() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "command");
    set(&mut view, "nav.external_command", "true");
    follow_with_enter(&mut view);
    assert_eq!(copied(), Vec::<String>::new());
    assert!(!status(&mut view).contains("copied:"));
}

#[test]
fn a_command_that_cannot_be_started_is_an_error_in_the_message_line() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "command");
    set(&mut view, "nav.external_command", "/no/such/program");
    follow_with_enter(&mut view);
    let row = status(&mut view);
    assert!(row.contains("/no/such/program"), "{row}");
    assert_eq!(copied(), Vec::<String>::new());
}

// Acceptance 5: sanitised or refused, never raw.

#[test]
fn a_url_with_a_control_or_bidi_character_is_refused_for_copy() {
    for (name, url) in HOSTILE {
        let (mut view, _tmp) = viewing(url);
        follow_with_enter(&mut view);
        assert_eq!(copied(), Vec::<String>::new(), "{name}: copied");
        assert_clean(&mut view);
        let row = status(&mut view);
        assert!(row.contains("refused"), "{name}: {row}");
        assert!(!row.contains("copied:"), "{name}: {row}");
        assert!(
            row.contains("evil.example") || *name == "mailto",
            "{name}: {row}"
        );
    }
}

// Acceptance 6: the options.

#[test]
fn both_options_are_listed_with_descriptions_and_schema() {
    let (mut view, _tmp) = viewing(URL);
    let list = ok(&mut view, "config.list", json!({}));
    let options = list["options"].as_array().unwrap();
    let find = |name: &str| {
        options
            .iter()
            .find(|o| o["name"] == name)
            .unwrap_or_else(|| panic!("{name} in the list"))
    };
    let open = find("nav.external_open");
    assert_eq!(open["default"], "copy");
    assert_eq!(open["value"], "copy");
    assert!(!open["description"].as_str().unwrap().is_empty());
    let schema = open["schema"].to_string();
    for word in ["copy", "command", "ask"] {
        assert!(schema.contains(word), "{schema}");
    }
    let command = find("nav.external_command");
    assert!(!command["description"].as_str().unwrap().is_empty());
    assert!(command["schema"].is_object());
}

#[test]
fn nav_external_open_accepts_the_three_values_and_nothing_else() {
    let (mut view, _tmp) = viewing(URL);
    for value in ["ask", "command", "copy"] {
        set(&mut view, "nav.external_open", value);
        assert_eq!(
            ok(
                &mut view,
                "config.get",
                json!({ "name": "nav.external_open" })
            ),
            json!(value)
        );
    }
    for bad in [
        json!("browser"),
        json!("Copy"),
        json!(""),
        json!(true),
        json!(3),
    ] {
        let error = dispatch(
            &mut view,
            "config.set",
            json!({ "name": "nav.external_open", "value": bad }),
        )
        .unwrap_err();
        assert_eq!(error["code"], -32602, "{bad}: {error}");
        assert_eq!(
            ok(
                &mut view,
                "config.get",
                json!({ "name": "nav.external_open" })
            ),
            json!("copy"),
            "{bad}: the value is unchanged"
        );
    }
}

// A command typed at the `:` prompt says what its key says.

/// A key as the terminal delivers it: the message line is seen to after
/// it, which `keys.feed` does not do.
fn press(view: &mut EventLoop, notation: &str) {
    view.sender()
        .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
        .unwrap();
    view.turn().unwrap();
}

/// `line` typed at the `:` prompt and run with Enter.
fn typed(view: &mut EventLoop, line: &str) {
    ok(view, "prompt.open", json!({ "kind": "command" }));
    ok(
        view,
        "prompt.edit",
        json!({ "action": "insert", "text": line }),
    );
    press(view, "enter");
}

/// The status line, after the path, when the only link of a viewer with `policy` was
/// followed by `how`; the path differs from one viewer to the next.
fn followed_under(policy: &str, how: fn(&mut EventLoop)) -> String {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", policy);
    set(
        &mut view,
        "nav.external_command",
        "pathlamp-no-such-program",
    );
    press(&mut view, "tab");
    how(&mut view);
    let line = status(&mut view);
    // The question of `ask` stands in place of the status line.
    line.split_once("start.md")
        .map_or(line.clone(), |(_, rest)| rest.to_owned())
}

#[test]
fn a_typed_view_follow_says_what_enter_says_under_every_policy() {
    for (policy, said) in [
        ("copy", "copied: https://example.org"),
        ("command", "pathlamp-no-such-program"),
        ("ask", "copy https://example.org"),
    ] {
        let entered = followed_under(policy, |view| press(view, "enter"));
        assert!(entered.contains(said), "{policy}: {entered:?}");
        let written = followed_under(policy, |view| typed(view, "view.follow"));
        assert_eq!(written, entered, "{policy}");
    }
}

#[test]
fn the_question_of_a_typed_follow_is_answered_by_the_next_key() {
    let (mut view, _tmp) = viewing(URL);
    set(&mut view, "nav.external_open", "ask");
    press(&mut view, "tab");
    typed(&mut view, "view.follow");
    press(&mut view, "y");
    assert_eq!(copied(), [URL]);
    let line = status(&mut view);
    assert!(line.contains(&format!("copied: {URL}")), "{line:?}");
}

#[test]
fn a_typed_yank_says_how_much_it_copied_until_the_next_key() {
    let (mut view, _tmp) = viewing(URL);
    typed(&mut view, "sel.yank target=line");
    let bytes = copied()[0].len();
    let line = status(&mut view);
    assert!(line.contains(&format!("copied {bytes} bytes")), "{line:?}");
    press(&mut view, "j");
    let line = status(&mut view);
    assert!(!line.contains("copied"), "{line:?}");
}

#[test]
fn a_typed_toggle_says_the_option_and_its_value() {
    let (mut view, _tmp) = viewing(URL);
    typed(&mut view, "config.toggle name=\"view.line_numbers\"");
    let line = status(&mut view);
    assert!(line.contains("view.line_numbers: on"), "{line:?}");
}

#[test]
fn a_typed_command_that_says_nothing_leaves_no_older_message() {
    let (mut view, _tmp) = viewing(URL);
    typed(&mut view, "sel.yank target=line");
    assert!(status(&mut view).contains("copied"), "the premise");
    typed(&mut view, "view.info");
    let line = status(&mut view);
    assert!(!line.contains("copied"), "{line:?}");
}

#[test]
fn the_error_of_a_typed_command_is_shown() {
    let (mut view, _tmp) = viewing(URL);
    typed(&mut view, "view.follow");
    let shown = lines(&mut view).join("\n");
    assert!(shown.contains("no link is focused"), "{shown}");
}
