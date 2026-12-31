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
