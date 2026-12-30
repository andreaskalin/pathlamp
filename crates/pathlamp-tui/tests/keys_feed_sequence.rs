//! Keys fed together act as keys pressed one by one: each key of one
//! `keys.feed` call is read in the key context the key before it left,
//! as the viewer's own keys are (the column cursor, a selection, a pane
//! or a prompt change the context between two keys). So do the keys a
//! key bound to `keys.feed` feeds (keys-feed-nested).

#[cfg(unix)]
mod from_a_pane_common;
mod mouse_common;
mod mouse_select_common;

use mouse_common::file;
use mouse_select_common::*;
use pathlamp_core::command::format_command_string;
use pathlamp_tui::EventLoop;
use proptest::prelude::*;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const THREE: &str = "one two three\nsecond line\nthird\n";

/// The three lines, up to the end of the last (`$`), not its newline.
const ALL_THREE: &str = "one two three\nsecond line\nthird";

/// `name` holding `THREE`, six directories down in a directory of its
/// own: five keys cannot climb out of it (`dir.up`), so no listing the
/// property sees is one other processes change.
fn deep(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let (dir, _) = file("unused.txt", "");
    let down = dir.path().join("a/b/c/d/e/f");
    std::fs::create_dir_all(&down).unwrap();
    let path = down.join(name);
    std::fs::write(&path, THREE).unwrap();
    (dir, path)
}

/// The working directory of the test that holds it: a temp directory
/// of its own, restored when the guard drops. A key can leave a
/// generated document (`results`, `help`) current; that has no path,
/// so `sym.references` and the like take the project root from the
/// working directory, and would index the repository the test runs in,
/// which `settle` cannot wait for. The working directory is the
/// process's, so the tests of this binary take turns.
struct WorkDirectory {
    before: std::path::PathBuf,
    // Dropped after `drop` has restored the directory, in this order.
    _dir: tempfile::TempDir,
    _turn: MutexGuard<'static, ()>,
}

fn work_directory() -> WorkDirectory {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let before = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    WorkDirectory {
        before,
        _dir: dir,
        _turn: turn,
    }
}

impl Drop for WorkDirectory {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.before).unwrap();
    }
}

fn viewer(path: &Path, profile: &str) -> EventLoop {
    let mut view = selecting_path(path, 100, 20);
    ok(&mut view, "keys.profile", json!({ "name": profile }));
    view
}

/// What `keys.feed` reports for `keys`, in one call.
fn together(view: &mut EventLoop, keys: &str) -> Vec<Value> {
    let fed = ok(view, "keys.feed", json!({ "keys": keys }));
    fed["dispatched"].as_array().unwrap().clone()
}

/// What `keys.feed` reports for each key of `keys` in a call of its own.
fn one_by_one(view: &mut EventLoop, keys: &str) -> Vec<Value> {
    keys.split(' ')
        .flat_map(|key| together(view, key))
        .collect()
}

fn commands(dispatched: &[Value]) -> Vec<&str> {
    dispatched
        .iter()
        .map(|d| d["command"].as_str().unwrap())
        .collect()
}

#[test]
fn v_v_g_dollar_in_one_call_selects_what_the_four_keys_fed_singly_select() {
    let _cwd = work_directory();
    let (_dir, path) = file("three.txt", THREE);
    let mut single = viewer(&path, "vi");
    let mut call = viewer(&path, "vi");

    let wanted = one_by_one(&mut single, "v v G $");
    assert_eq!(selected(&mut single).as_deref(), Some(ALL_THREE));
    let fed = together(&mut call, "v v G $");

    assert_eq!(commands(&fed), commands(&wanted));
    assert_eq!(fed, wanted);
    assert_eq!(selected(&mut call), selected(&mut single));
    assert_eq!(sel_range(&mut call), sel_range(&mut single));
}

/// A generated document (`help`) has no path of its own, so a name
/// looked up in it takes its project root from the working directory.
/// The viewers of this file work from a temp directory, so no key can
/// index or walk the repository the test runs in.
#[test]
fn a_generated_document_has_a_root_outside_the_repository_the_test_runs_in() {
    let _cwd = work_directory();
    let (_dir, path) = file("three.txt", THREE);
    let mut view = viewer(&path, "vi");
    ok(&mut view, "help.open", json!({}));
    let root = ok(&mut view, "fs.root", json!({}))["root"]
        .as_str()
        .unwrap()
        .to_owned();
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    assert!(
        !Path::new(&root).starts_with(checkout) && !checkout.starts_with(&root),
        "root {root} is the checkout {checkout:?} or inside it"
    );
}

/// A call whose keys ask for a redraw ends in a full present, as when
/// the keys are typed: the view is not a frame behind.
#[test]
fn a_redraw_among_the_keys_of_one_call_still_gives_a_full_present() {
    let _cwd = work_directory();
    let (_dir, path) = file("three.txt", THREE);
    for (profile, keys) in [("vi", "r j"), ("emacs", "ctrl-l }"), ("vi", "j r")] {
        let mut view = viewer(&path, profile);
        let presents = view.front_end().redraws().len();
        together(&mut view, keys);
        let redraws = view.front_end().redraws();
        assert_eq!(redraws.len(), presents + 1, "{profile} {keys}");
        assert!(redraws.last().unwrap().full, "{profile} {keys}");
    }
}

/// A parameter `keys.feed` does not have is refused, however many keys
/// are fed.
#[test]
fn an_unknown_parameter_is_refused_with_one_key_and_with_several() {
    let _cwd = work_directory();
    let (_dir, path) = file("three.txt", THREE);
    let mut view = viewer(&path, "vi");
    let refused = |view: &mut EventLoop, keys: &str| {
        dispatch(view, "keys.feed", json!({ "keys": keys, "wiat": true })).unwrap_err()
    };
    let one = refused(&mut view, "j");
    assert_eq!(one["data"]["kind"], "rpc.unknown_param");
    assert_eq!(refused(&mut view, "j j"), one);
}

/// The single-key bindings of the shipped profiles the property feeds:
/// those of the contexts a key can leave one in, but not the ones that
/// end the session or hand the terminal to another program in any of them
/// (`v` of less selects in the cursor mode and opens the editor outside it).
fn pool(profile: &str) -> Vec<String> {
    let _cwd = work_directory();
    let (_dir, path) = file("pool.txt", THREE);
    let mut view = viewer(&path, profile);
    let mut keys = Vec::new();
    let mut never = Vec::new();
    for context in ["document", "cursor", "select"] {
        let effective = ok(&mut view, "keys.effective", json!({ "context": context }));
        for binding in effective["bindings"].as_array().unwrap() {
            let (notation, command) = (
                binding["keys"].as_str().unwrap(),
                binding["command"].as_str().unwrap(),
            );
            let method = command.split(' ').next().unwrap();
            let hands_over = ["session.close", "term.", "user.", "edit", "open.external"]
                .iter()
                .any(|bad| method.starts_with(bad));
            // A name looked up (`sym.references`, `sym.definition`) asks
            // an index that a job builds beside the call, so what it
            // reports, "indexing" or the result, depends on timing: two
            // sessions fed alike can differ, whatever the keys before.
            let looks_up = method.starts_with("sym.");
            if hands_over {
                never.push(notation.to_owned());
            } else if !notation.contains(' ') && !notation.contains('<') && !looks_up {
                keys.push(notation.to_owned());
            }
        }
    }
    keys.retain(|key| !never.contains(key));
    keys.sort();
    keys.dedup();
    keys
}

fn sequence() -> impl Strategy<Value = (&'static str, Vec<String>)> {
    prop::sample::select(vec!["vi", "emacs", "less"]).prop_flat_map(|profile| {
        let keys = pool(profile);
        (
            Just(profile),
            prop::collection::vec(prop::sample::select(keys), 1..=5),
        )
    })
}

/// Turns the loop until no job runs, no walk is announced on the screen
/// and the screen has stopped changing, so that what a finder lists is
/// what its walk found, not what it had found so far. Fails after
/// `SETTLE`.
fn settle(view: &mut EventLoop) {
    const SETTLE: Duration = Duration::from_secs(30);
    let start = Instant::now();
    let mut before = None;
    loop {
        let running = ok(view, "job.list", json!({}))["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|job| job["state"] == "running");
        let shown = screen(view);
        let walking = shown.iter().any(|row| row.contains("walking: "));
        if !running && !walking && before.as_ref() == Some(&shown) {
            return;
        }
        assert!(
            start.elapsed() < SETTLE,
            "the view did not settle: {shown:?}"
        );
        before = Some(shown);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// What a reader sees of the view: the selection, the cursor and the
/// screen.
fn state(view: &mut EventLoop) -> Value {
    settle(view);
    json!({
        "selected": selected(view),
        "range": sel_range(view),
        "cursor": dispatch(view, "view.cursor", json!({})).unwrap_or_else(|error| error),
        "screen": screen(view),
    })
}

/// Feeds `keys` of `profile` in one call and one by one, and compares.
fn fed_alike(profile: &str, keys: &[String]) -> Result<(), TestCaseError> {
    let _cwd = work_directory();
    let typed = keys.join(" ");
    let (_dir, path) = deep("three.txt");
    let mut single = viewer(&path, profile);
    let mut call = viewer(&path, profile);

    let wanted = one_by_one(&mut single, &typed);
    let fed = together(&mut call, &typed);

    prop_assert_eq!(commands(&fed), commands(&wanted), "{} {}", profile, typed);
    prop_assert_eq!(&fed, &wanted, "{} {}", profile, typed);
    prop_assert_eq!(
        state(&mut call),
        state(&mut single),
        "{} {}",
        profile,
        typed
    );
    Ok(())
}

/// Feeds `keys` of `profile` through a key bound to them (`f12`, which
/// no shipped profile binds, pressed in the document context the viewer
/// starts in) and one by one, and compares. Both viewers have the
/// binding: the key help (`f1`, `g ?`) lists user bindings, so a viewer
/// without it would show another page.
fn fed_alike_bound(profile: &str, keys: &[String]) -> Result<(), TestCaseError> {
    let _cwd = work_directory();
    let typed = keys.join(" ");
    let (_dir, path) = deep("three.txt");
    let mut single = viewer(&path, profile);
    let mut call = viewer(&path, profile);
    let command = format_command_string("keys.feed", &json!({ "keys": typed }));
    for view in [&mut single, &mut call] {
        ok(
            view,
            "keys.bind",
            json!({ "context": "document", "keys": "f12", "command": command }),
        );
    }

    let wanted = one_by_one(&mut single, &typed);
    let outer = together(&mut call, "f12");

    prop_assert_eq!(outer.len(), 1, "{} {}: {:?}", profile, typed, outer);
    let fed = outer[0]["result"]["dispatched"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    prop_assert_eq!(commands(&fed), commands(&wanted), "{} {}", profile, typed);
    prop_assert_eq!(&fed, &wanted, "{} {}", profile, typed);
    prop_assert_eq!(
        state(&mut call),
        state(&mut single),
        "{} {}",
        profile,
        typed
    );
    Ok(())
}

/// The seeds of 2026-12-09 and 2026-12-10 (`emacs f1 alt-> alt-, N`,
/// `emacs ctrl-f alt-, N`): `alt-,` looks a name up from a generated
/// document, and the walk it starts is of the temp directory, so the
/// view settles.
#[test]
fn a_name_looked_up_in_a_generated_document_indexes_only_the_temp_directory() {
    let _cwd = work_directory();
    for typed in ["f1 alt-> alt-, N", "ctrl-f alt-, N"] {
        let (_dir, path) = deep("three.txt");
        let mut view = viewer(&path, "emacs");
        together(&mut view, typed);
        settle(&mut view);
    }
}

/// The send key is among the keys of the walks: with something selected
/// it opens the list of the panes of the multiplexer the viewer runs in,
/// and `enter` sends to one. The maintainer runs the tests in a pane
/// himself, so a walk that comes there starts no program.
#[cfg(unix)]
#[test]
fn a_walk_that_presses_the_send_key_starts_no_program() {
    use from_a_pane_common::{MUXES, from_a_pane};
    from_a_pane(
        "a_walk_that_presses_the_send_key_starts_no_program",
        &MUXES,
        || {
            let walk = ["v", "v", "S", "enter"];
            let pool = pool("vi");
            for key in walk {
                assert!(pool.iter().any(|k| k == key), "{key} is no key of a walk");
            }
            let _cwd = work_directory();
            let (_dir, path) = deep("three.txt");
            let mut view = viewer(&path, "vi");
            let pressed: Vec<String> = walk
                .iter()
                .flat_map(|key| {
                    let fed = together(&mut view, key);
                    settle(&mut view);
                    fed
                })
                .map(|fed| fed["command"].as_str().unwrap().to_owned())
                .collect();
            assert!(pressed.iter().any(|c| c == "view.send"), "{pressed:?}");
        },
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn a_sequence_fed_in_one_call_does_what_its_keys_fed_one_by_one_do(
        (profile, keys) in sequence(),
    ) {
        fed_alike(profile, &keys)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn a_sequence_fed_by_a_bound_key_does_what_its_keys_fed_one_by_one_do(
        (profile, keys) in sequence(),
    ) {
        fed_alike_bound(profile, &keys)?;
    }
}
