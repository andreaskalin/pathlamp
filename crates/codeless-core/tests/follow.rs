//! `nav.follow` through `Session::dispatch`, on a throwaway project.

use std::fs;
use std::path::PathBuf;

use codeless_command::code;
use codeless_core::Session;
use serde_json::{Value, json};

/// A project with `.git`, `main.md` holding the links below, and the
/// files they point at. Links, in order: l1 other.md, l2 other.md#second-part,
/// l3 other.md#no-such-heading, l4 #intro, l5 gone.md, l6 src.rs:3:2,
/// l7 other.md#L2, l8 https://example.org/x, l9 mailto:a@b.c,
/// l10 other.md:2.
fn project(name: &str) -> PathBuf {
    let base = fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("codeless-follow-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::write(
        base.join("main.md"),
        "# Intro\n\n[one](other.md) [two](other.md#second-part)\n\
         [three](other.md#no-such-heading) [four](#end)\n\
         [five](gone.md) [six](src.rs:3:2) [seven](other.md#L2) [eight](https://example.org/x) [nine](mailto:a@b.c) [ten](other.md:2)\n\n\
         padding\n\n# End\n",
    )
    .unwrap();
    fs::write(base.join("other.md"), "# First\n\ntext\n\n# Second part\n").unwrap();
    fs::write(base.join("src.rs"), "a\nb\nc d\n").unwrap();
    base
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(name: &str) -> (Session, PathBuf) {
    let base = project(name);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("main.md")}),
    );
    (session, base)
}

fn follow(session: &mut Session, link: &str) -> Value {
    call(session, "nav.follow", json!({"link": link}))
}

fn error(session: &mut Session, link: &str) -> (i32, String) {
    let e = session
        .dispatch("nav.follow", json!({"link": link}))
        .unwrap_err();
    (e.code(), e.kind().to_owned())
}

fn at(location: &Value) -> (String, u64) {
    (
        location["path"].as_str().unwrap().to_owned(),
        location["pos"]["line"].as_u64().unwrap(),
    )
}

fn p(base: &std::path::Path, name: &str) -> String {
    base.join(name).to_string_lossy().into_owned()
}

#[test]
fn an_explicit_link_to_another_file_opens_it_at_the_start() {
    let (mut s, base) = opened("file");
    let r = follow(&mut s, "l1");
    assert_eq!(r["kind"], "location");
    assert!(r.get("url").is_none());
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 1));
    assert_eq!(s.current_document().unwrap().path, p(&base, "other.md"));
}

#[test]
fn an_anchor_and_a_line_suffix_become_positions() {
    let (mut s, base) = opened("pos");
    let r = follow(&mut s, "l2");
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 5));
    call(&mut s, "nav.back", json!({}));
    let r = follow(&mut s, "l7");
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 2));
    call(&mut s, "nav.back", json!({}));
    let r = follow(&mut s, "l6");
    assert_eq!(at(&r["location"]), (p(&base, "src.rs"), 3));
    assert_eq!(r["location"]["pos"]["col"], 2);
}

#[test]
fn a_missing_heading_is_1001_no_anchor() {
    let (mut s, _) = opened("noanchor");
    assert_eq!(
        error(&mut s, "l3"),
        (code::NOT_FOUND, "nav.no_anchor".into())
    );
}

#[test]
fn an_anchor_in_the_same_document_moves_without_a_reload() {
    let (mut s, base) = opened("same");
    let revision = call(&mut s, "doc.info", json!({}))["revision"].clone();
    let r = follow(&mut s, "l4");
    assert_eq!(at(&r["location"]), (p(&base, "main.md"), 9));
    assert_eq!(call(&mut s, "doc.info", json!({}))["revision"], revision);
    assert_eq!(
        call(&mut s, "session.info", json!({}))["location"]["pos"]["line"],
        9
    );
    let back = call(&mut s, "nav.back", json!({}));
    assert_eq!(at(&back), (p(&base, "main.md"), 1));
}

#[test]
fn the_place_left_is_in_the_history_with_the_reported_cursor() {
    let (mut s, base) = opened("history");
    call(&mut s, "nav.update", json!({"line": 3, "col": 5}));
    follow(&mut s, "l1");
    let back = call(&mut s, "nav.back", json!({}));
    assert_eq!(at(&back), (p(&base, "main.md"), 3));
    assert_eq!(back["pos"]["col"], 5);
}

#[test]
fn an_absent_id_is_1001() {
    let (mut s, _) = opened("absent");
    assert_eq!(error(&mut s, "l99").0, code::NOT_FOUND);
}

#[test]
fn an_id_of_another_document_is_1001() {
    let (mut s, _) = opened("other");
    follow(&mut s, "l1");
    // other.md has no links.
    assert_eq!(error(&mut s, "l1").0, code::NOT_FOUND);
}

#[test]
fn a_target_that_does_not_resolve_is_1001() {
    let (mut s, _) = opened("missing");
    assert_eq!(error(&mut s, "l5").0, code::NOT_FOUND);
}

#[test]
fn nothing_open_is_1001() {
    let mut s = Session::new();
    assert_eq!(error(&mut s, "l1").0, code::NOT_FOUND);
}

#[test]
fn an_https_link_returns_the_url_and_sets_no_location() {
    let (mut s, base) = opened("https");
    let r = follow(&mut s, "l8");
    assert_eq!(r["kind"], "external");
    assert_eq!(r["url"], "https://example.org/x");
    assert!(r.get("location").is_none());
    assert_eq!(s.current_document().unwrap().path, p(&base, "main.md"));
}

#[test]
fn following_an_external_link_leaves_the_history_alone() {
    let (mut s, _) = opened("exthistory");
    let before = call(&mut s, "nav.history", json!({}));
    follow(&mut s, "l8");
    follow(&mut s, "l9");
    assert_eq!(call(&mut s, "nav.history", json!({})), before);
}

#[test]
fn a_mailto_link_is_external_and_a_line_suffix_is_not() {
    let (mut s, base) = opened("mailto");
    let r = follow(&mut s, "l9");
    assert_eq!(r["kind"], "external");
    assert_eq!(r["url"], "mailto:a@b.c");
    let r = follow(&mut s, "l10");
    assert_eq!(r["kind"], "location");
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 2));
}
