//! While the lines that match a pattern are looked for, no key is held up
//! (filter-beside-the-loop, release 5): Enter of `&`, and a key or a line of
//! the command prompt that runs `search.filter_lines`, wait for the search
//! worker as the Enter of `/` does, with the keys after them behind them.
//! What the reader ends up with is what an instant search gives.

mod search_held_common;

use search_held_common::*;
use serde_json::{Value, json};

/// `view` with the less profile, whose `&` asks for a pattern.
fn less(mut view: Viewer) -> Viewer {
    view.run("keys.profile", json!({ "name": "less" }));
    view
}

/// A viewer whose search can be held and its twin, whose search is instant.
fn twins() -> (Viewer, Viewer) {
    (less(Viewer::held(TEXT)), less(Viewer::instant(TEXT)))
}

/// `&`, `pattern` and Enter.
fn filter(view: &mut Viewer, pattern: &str) {
    view.key("&");
    view.type_keys(pattern);
    view.key("enter");
}

/// Has `press` begin a search, which is held when this returns.
fn held_by(view: &mut Viewer, press: impl FnOnce(&mut Viewer)) {
    let arrived = view.gate().arrived();
    view.close();
    press(view);
    view.gate().wait_arrived(arrived + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
}

/// The directory pane open and focused beside the document.
fn focus_pane(view: &mut Viewer) {
    view.run("pane.open", json!({ "name": "dir" }));
    view.run("pane.focus", json!({ "name": "dir" }));
}

/// Another client closes the document.
fn close(view: &mut Viewer) {
    let path = view.path.clone();
    view.run("doc.close", json!({ "path": path }));
}

/// What the reader has, and which pane has the focus.
fn whole(view: &mut Viewer) -> (Seen, Value) {
    let panes = view.run("pane.list", json!({}));
    (view.seen(), panes)
}

/// Nothing is asked for and no prompt is open.
fn is_at_rest(view: &mut Viewer) {
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with('&'), "{:?}", view.prompt());
}

/// `TEXT` with one `beta` gone and two lines added above.
fn changed() -> String {
    format!("zzz 1\nzzz 2\n{}", TEXT.replace("a beta two", "a gone two"))
}

#[test]
fn enter_and_the_keys_after_it_wait_and_run_in_their_order() {
    let (mut view, mut twin) = twins();
    filter(&mut twin, "beta");
    assert!(twin.shows("alpine beta"), "{:#?}", twin.screen());
    assert!(!twin.shows("alpha one"), "the fixture: a filtered list");
    twin.key("j");

    let began = view.seen();
    held_by(&mut view, |view| filter(view, "beta"));
    view.key("j");
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.at(), began.at, "nothing has run");
    assert_eq!(view.history(), began.history);

    view.release();
    is_at_rest(&mut view);
    assert_eq!(view.seen(), twin.seen());
}

/// `key` while Enter of `&` waits: no list, nothing in the history, the
/// prompt closed, and the keys behind Enter dropped.
fn ends_at_once(key: &str, prepare: fn(&mut Viewer)) {
    let (mut view, _) = twins();
    prepare(&mut view);
    let began = whole(&mut view);
    held_by(&mut view, |view| filter(view, "beta"));
    view.keys(&["j", "j"]);
    assert_eq!(whole(&mut view).1, began.1, "the focus waits too");

    view.key(key);
    is_at_rest(&mut view);
    assert_eq!(whole(&mut view), began, "at once, the search still held");

    view.release();
    is_at_rest(&mut view);
    assert_eq!(whole(&mut view), began, "and after the worker is done");
}

#[test]
fn escape_ends_a_waiting_filter() {
    ends_at_once("esc", |_| ());
}

#[test]
fn ctrl_c_ends_a_waiting_filter() {
    ends_at_once("ctrl-c", |_| ());
}

#[test]
fn escape_leaves_the_focus_in_the_directory_pane() {
    ends_at_once("esc", focus_pane);
}

#[test]
fn beside_the_directory_pane_the_focus_goes_to_the_document_with_the_list() {
    let (mut view, mut twin) = twins();
    focus_pane(&mut twin);
    filter(&mut twin, "beta");
    let wanted = whole(&mut twin);
    assert_eq!(wanted.1["focus"], "document", "the fixture: {}", wanted.1);

    focus_pane(&mut view);
    held_by(&mut view, |view| filter(view, "beta"));
    view.release();
    is_at_rest(&mut view);
    assert_eq!(whole(&mut view), wanted);
}

/// A list of results beside the pane keeps the links its lines have.
#[test]
fn a_list_beside_the_directory_pane_is_filtered_with_its_links() {
    let links = |view: &mut Viewer| {
        let links = view.run("doc.links", json!({}));
        let links = links["links"].as_array().unwrap();
        let line = |link: &Value| {
            let target = link["target"].as_str().unwrap();
            target.rsplit("doc.txt").next().unwrap().to_owned()
        };
        links.iter().map(line).collect::<Vec<_>>()
    };
    let prepare = |view: &mut Viewer| {
        filter(view, "beta");
        view.settle();
        focus_pane(view);
    };
    let (mut view, mut twin) = twins();
    prepare(&mut twin);
    filter(&mut twin, "al");
    let wanted = links(&mut twin);
    assert_eq!(wanted, [":3:1", ":5:1"], "the fixture");

    prepare(&mut view);
    held_by(&mut view, |view| filter(view, "al"));
    view.release();
    assert_eq!(links(&mut view), wanted);
    assert_eq!(whole(&mut view), whole(&mut twin));
}

/// The worker finds it out: the prompt stays with the message, and nothing
/// else has changed.
#[test]
fn a_pattern_that_does_not_compile_is_refused_after_the_wait() {
    for prepare in [|_: &mut Viewer| (), focus_pane] {
        let (mut view, mut twin) = twins();
        prepare(&mut twin);
        filter(&mut twin, "be(");
        assert!(twin.prompt().starts_with("&be("), "{:?}", twin.prompt());

        prepare(&mut view);
        held_by(&mut view, |view| filter(view, "be("));
        view.release();
        assert!(!view.shows("searching…"), "{:#?}", view.screen());
        assert_eq!(view.status(), twin.status());
        assert_eq!(whole(&mut view), whole(&mut twin));
    }
}

#[test]
fn a_reload_starts_the_search_again_in_the_new_text() {
    let (mut view, mut twin) = twins();
    twin.reload(&changed());
    filter(&mut twin, "beta");
    assert!(!twin.shows("a gone two"), "{:#?}", twin.screen());

    held_by(&mut view, |view| filter(view, "beta"));
    view.reload(&changed());
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    is_at_rest(&mut view);
    assert_eq!(view.seen(), twin.seen());
}

/// A document that grows faster than it is searched still gives a list: of
/// the lines there were when Enter was pressed.
#[test]
fn text_added_at_the_end_lets_the_search_go_on() {
    let (mut view, mut twin) = twins();
    filter(&mut twin, "beta");

    held_by(&mut view, |view| filter(view, "beta"));
    let asked = view.gate().arrived();
    for more in ["beta 1\n", "beta 1\nbeta 2\n"] {
        view.reload(&format!("{TEXT}{more}"));
        assert!(view.shows("searching…"), "{:#?}", view.screen());
    }
    assert_eq!(view.gate().arrived(), asked, "the search began anew");
    view.release();
    assert_eq!(view.seen().rows, twin.seen().rows);
}

#[test]
fn closing_the_document_ends_the_wait() {
    let (mut view, _) = twins();
    held_by(&mut view, |view| filter(view, "beta"));
    close(&mut view);
    is_at_rest(&mut view);

    view.release();
    is_at_rest(&mut view);
    let list = view.run("doc.list", json!({}));
    assert_eq!(list["documents"], json!([]), "{list}");
}

/// The file beside the pane, closed while Enter waits or before it, is
/// opened again and filtered.
#[test]
fn a_document_beside_the_directory_pane_that_is_closed_is_filtered() {
    let (mut view, mut twin) = twins();
    focus_pane(&mut twin);
    close(&mut twin);
    filter(&mut twin, "beta");
    let wanted = whole(&mut twin);
    assert!(!twin.shows("alpha one"), "{:#?}", twin.screen());

    focus_pane(&mut view);
    held_by(&mut view, |view| filter(view, "beta"));
    close(&mut view);
    view.release();
    is_at_rest(&mut view);
    assert_eq!(whole(&mut view), wanted);

    let (mut view, _) = twins();
    focus_pane(&mut view);
    close(&mut view);
    filter(&mut view, "beta");
    is_at_rest(&mut view);
    assert_eq!(whole(&mut view), wanted);
}

#[test]
fn a_line_of_the_command_prompt_waits_too() {
    let run = |view: &mut Viewer| {
        view.key(":");
        view.type_keys("search.filter_lines");
        view.key("space");
        view.type_keys("pattern=beta");
        view.key("enter");
    };
    let (mut view, mut twin) = twins();
    run(&mut twin);
    twin.key("j");
    assert!(twin.shows("alpine beta"), "{:#?}", twin.screen());

    let began = view.seen();
    held_by(&mut view, run);
    view.key("j");
    assert_eq!(view.at(), began.at, "nothing has run");
    assert_eq!(view.history(), began.history);
    view.release();
    assert_eq!(view.seen(), twin.seen());

    let (mut view, _) = twins();
    held_by(&mut view, run);
    view.key("esc");
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert!(!view.prompt().starts_with(':'), "{:?}", view.prompt());
    view.release();
    assert_eq!(view.seen(), began);
}

/// `Q` runs `command`.
fn bind(view: &mut Viewer, command: &str) {
    let params = json!({ "keys": "Q", "command": command, "context": "document" });
    view.run("keys.bind", params);
}

#[test]
fn a_key_bound_to_the_command_waits_too() {
    let (mut view, mut twin) = twins();
    for view in [&mut view, &mut twin] {
        bind(view, "search.filter_lines pattern=beta");
    }
    twin.keys(&["Q", "j"]);

    let began = view.seen();
    held_by(&mut view, |view| view.key("Q"));
    view.key("j");
    assert_eq!(view.seen(), began, "nothing has run");
    view.release();
    assert_eq!(view.seen(), twin.seen());
}

/// Both want the worker, which looks for one thing at a time.
#[test]
fn a_search_in_progress_over_a_reload_goes_first() {
    let prepare = |view: &mut Viewer| {
        bind(view, "search.filter_lines pattern=beta");
        view.run("search.start", json!({ "pattern": "al" }));
    };
    let (mut view, mut twin) = twins();
    prepare(&mut twin);
    twin.reload(&changed());
    twin.key("Q");
    assert!(twin.shows("alpine beta"), "{:#?}", twin.screen());

    prepare(&mut view);
    let held = view.gate().arrived();
    view.close();
    view.reload(&changed());
    view.key("Q");
    view.gate().wait_arrived(held + 1);
    assert!(view.shows("searching…"), "{:#?}", view.screen());
    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
    assert_eq!(view.seen(), twin.seen());
}

/// The search in progress and the filter are not asked for in turns, each
/// giving up what the other looks for.
#[test]
fn a_waiting_filter_and_the_search_in_progress_ask_once() {
    let mut view = Viewer::held(TEXT);
    let command = "search.filter_lines pattern=beta";
    let params = json!({ "keys": "Q", "command": command, "context": "document" });
    view.run("keys.bind", params);
    view.run("search.start", json!({ "pattern": "al" }));
    view.settle();
    let before = view.gate().arrived();
    view.close();
    view.reload(&format!("zzz\n{TEXT}"));
    view.key("Q");
    view.gate().wait_arrived(before + 1);
    for _ in 0..10 {
        view.pump();
        // A search begun in this turn has the time to arrive.
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(view.gate().arrived(), before + 1);
    view.release();
    assert!(!view.shows("searching…"), "{:#?}", view.screen());
}

/// It is not opened again either.
#[test]
fn a_pattern_that_does_not_compile_leaves_a_closed_document_and_the_focus() {
    let (mut view, _) = twins();
    focus_pane(&mut view);
    close(&mut view);
    let open = view.run("doc.list", json!({}));
    filter(&mut view, "be(");
    view.settle();
    let panes = view.run("pane.list", json!({}));
    assert_eq!(panes["focus"], "dir", "{panes}");
    assert_eq!(view.run("doc.list", json!({})), open);
}
