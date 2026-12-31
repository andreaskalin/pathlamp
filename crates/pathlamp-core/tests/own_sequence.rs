//! A key sequence of the reader's own whose first key a shipped profile
//! binds, through the dispatcher (release 5,
//! own-sequence-before-a-shipped-key).

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_keymap::parse;
use serde_json::{Value, json};

const PROFILES: [&str; 3] = ["vi", "emacs", "less"];

/// The reader's sequence on `S`, bound to a command that says so.
const S_A: &str = "[keys.document]\n\"S a\" = \"config.get name=view.wrap\"\n";

fn session(profile: &str, keys: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-ownsequence-")
        .tempdir()
        .unwrap();
    let file = temp.path().join("config.toml");
    fs::write(&file, format!("keys.profile = \"{profile}\"\n{keys}")).unwrap();
    let session = Session::with_config(
        &[],
        load(ConfigSpec {
            file: Some(file.clone()),
            ..ConfigSpec::default()
        }),
    );
    (temp, session, file)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The command strings `keys` runs.
fn fed(session: &mut Session, keys: &str, wait: bool) -> Vec<String> {
    let fed = call(session, "keys.feed", json!({"keys": keys, "wait": wait}));
    fed["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn my_sequence_waits_for_its_second_key_and_the_first_alone_does_nothing() {
    for profile in PROFILES {
        let (_dir, mut session, _) = session(profile, S_A);
        let typed = session.feed_key(parse("S").unwrap());
        assert!(typed.dispatched.is_empty(), "{profile}");
        assert_eq!(typed.pending_timeout, None, "{profile}");
        assert_eq!(fed(&mut session, "a", false), ["config.get name=view.wrap"]);
        assert_eq!(fed(&mut session, "S", true), [""; 0], "{profile}");
    }
}

#[test]
fn a_key_that_0_2_2_bound_runs_by_the_timeout_beside_my_sequence() {
    let less = "[keys.document]\n\"g s\" = \"config.list\"\n\"& &\" = \"config.list\"\n";
    let (_dir, mut session, _) = session("less", less);
    assert_eq!(
        fed(&mut session, "g", true),
        ["view.goto target=line value=1"]
    );
    assert_eq!(fed(&mut session, "&", true), ["prompt.open kind=lines"]);
    call(&mut session, "keys.feed", json!({"keys": "esc"}));
    assert_eq!(fed(&mut session, "g s", false), ["config.list"]);
    for profile in PROFILES {
        let (_dir, mut session, _) =
            self::session(profile, "[keys.document]\n\"j k\" = \"config.list\"\n");
        assert_eq!(
            fed(&mut session, "j", true),
            ["view.scroll unit=line"],
            "{profile}"
        );
        assert_eq!(fed(&mut session, "j k", false), ["config.list"]);
    }
}

#[test]
fn a_sequence_that_config_reload_brings_or_takes_counts_at_once() {
    let (_dir, mut session, file) = session("vi", "");
    fs::write(&file, S_A).unwrap();
    call(&mut session, "config.reload", json!({}));
    assert_eq!(fed(&mut session, "S", true), [""; 0]);
    assert_eq!(
        fed(&mut session, "S a", false),
        ["config.get name=view.wrap"]
    );
    fs::write(&file, "").unwrap();
    call(&mut session, "config.reload", json!({}));
    assert_eq!(fed(&mut session, "S", false), ["view.send"]);
}

#[test]
fn guard_with_the_key_bound_by_me_as_well_both_work_as_the_timeout_says() {
    let both = format!("{S_A}\"S\" = \"config.get name=view.tab_width\"\n");
    for profile in PROFILES {
        let (_dir, mut session, _) = session(profile, &both);
        assert_eq!(
            fed(&mut session, "S a", false),
            ["config.get name=view.wrap"]
        );
        assert_eq!(
            fed(&mut session, "S", true),
            ["config.get name=view.tab_width"],
            "{profile}"
        );
    }
}

#[test]
fn guard_without_a_sequence_of_mine_the_key_sends() {
    for profile in PROFILES {
        let (_dir, mut session, _) = session(profile, "");
        assert_eq!(fed(&mut session, "S", false), ["view.send"], "{profile}");
    }
}

fn bindings(session: &mut Session, context: &str) -> Vec<Value> {
    let effective = call(session, "keys.effective", json!({"context": context}));
    effective["bindings"].as_array().unwrap().clone()
}

/// The problems `keys.lint` lists as information about the reader's keys.
fn told(session: &mut Session, params: Value) -> Vec<(String, String, String, String)> {
    let report = call(session, "keys.lint", params);
    assert_eq!(report["errors"], json!([]));
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    report["info"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| text(&p["problem"]).contains("your own"))
        .map(|p| {
            (
                text(&p["profile"]),
                text(&p["context"]),
                text(&p["command"]),
                text(&p["problem"]),
            )
        })
        .collect()
}

const GIVES_WAY: &str = "the shipped `S` gives way to `S a` of your own keys, so `S` \
                         alone does nothing; bind `S` too to have both";

#[test]
fn keys_lint_says_which_shipped_key_gives_way() {
    let (_dir, mut session, _) = session("vi", S_A);
    let row = |profile: &str| {
        (
            profile.to_owned(),
            "document".to_owned(),
            "view.send".to_owned(),
            GIVES_WAY.to_owned(),
        )
    };
    assert_eq!(
        told(&mut session, json!({})),
        [row("vi"), row("emacs"), row("less")]
    );
    assert_eq!(
        told(&mut session, json!({"profiles": ["less"]})),
        [row("less")]
    );
}

#[test]
fn guard_keys_lint_says_nothing_of_keys_that_take_no_shipped_one() {
    let keys = "[keys.document]\n\"s a\" = \"config.list\"\n\"S\" = \"config.list\"\n\
                \"S b\" = \"config.list\"\n\"esc x\" = \"config.list\"\n";
    let (_dir, mut session, _) = session("less", keys);
    assert_eq!(told(&mut session, json!({})), []);
}

#[test]
fn a_key_of_my_own_on_search_filter_lines_has_its_label() {
    for profile in PROFILES {
        let keys = "[keys.document]\n\"ctrl-g\" = \"search.filter_lines\"\n";
        let (_dir, mut session, _) = session(profile, keys);
        let bound = bindings(&mut session, "document");
        let mine = bound.iter().find(|b| b["keys"] == "ctrl-g").unwrap();
        assert_eq!(mine["label"], "filter lines", "{profile}");
        assert_eq!(mine["group"], "search", "{profile}");
    }
}
