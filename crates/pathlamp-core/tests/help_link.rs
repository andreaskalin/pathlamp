//! The key help names the `link` context (P121): in the less profile,
//! `enter` there follows.

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

#[test]
fn the_help_of_the_less_profile_lists_enter_under_link() {
    let mut session = Session::new();
    call(&mut session, "keys.profile", json!({"name": "less"}));
    call(&mut session, "help.open", json!({"context": "link"}));
    let text = call(&mut session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let section = text
        .split_once("\n## link\n")
        .expect("a section for `link`")
        .1;
    let section = section.split("\n## ").next().unwrap();
    let follow = section
        .lines()
        .find(|line| line.contains("view.follow"))
        .unwrap_or_else(|| panic!("no `view.follow` under link: {section}"));
    assert!(follow.contains("enter"), "{follow}");
}
