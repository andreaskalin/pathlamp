//! `nav.follow` through `Session::dispatch`, on a throwaway project.

use std::fs;
use std::path::PathBuf;

use pathlamp_command::code;
use pathlamp_core::Session;
use serde_json::{Value, json};

/// A project with `.git`, `main.md` holding the links below, and the
/// files they point at. Links, in order: l1 other.md, l2 other.md#second-part,
/// l3 other.md#no-such-heading, l4 #intro, l5 gone.md, l6 src.rs:3:2,
/// l7 other.md#L2, l8 https://example.org/x, l9 mailto:a@b.c,
/// l10 other.md:2.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-follow-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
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
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("main.md")}),
    );
    (dir, session, base)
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
    let (_dir, mut s, base) = opened("file");
    let r = follow(&mut s, "l1");
    assert_eq!(r["kind"], "location");
    assert!(r.get("url").is_none());
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 1));
    assert_eq!(s.current_document().unwrap().path, p(&base, "other.md"));
}

#[test]
fn an_anchor_and_a_line_suffix_become_positions() {
    let (_dir, mut s, base) = opened("pos");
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
    let (_dir, mut s, _) = opened("noanchor");
    assert_eq!(
        error(&mut s, "l3"),
        (code::NOT_FOUND, "nav.no_anchor".into())
    );
}

#[test]
fn an_anchor_in_the_same_document_moves_without_a_reload() {
    let (_dir, mut s, base) = opened("same");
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
    let (_dir, mut s, base) = opened("history");
    call(&mut s, "nav.update", json!({"line": 3, "col": 5}));
    follow(&mut s, "l1");
    let back = call(&mut s, "nav.back", json!({}));
    assert_eq!(at(&back), (p(&base, "main.md"), 3));
    assert_eq!(back["pos"]["col"], 5);
}

#[test]
fn an_absent_id_is_1001() {
    let (_dir, mut s, _) = opened("absent");
    assert_eq!(error(&mut s, "l99").0, code::NOT_FOUND);
}

#[test]
fn an_id_of_another_document_is_1001() {
    let (_dir, mut s, _) = opened("other");
    follow(&mut s, "l1");
    // other.md has no links.
    assert_eq!(error(&mut s, "l1").0, code::NOT_FOUND);
}

#[test]
fn a_target_that_does_not_resolve_is_1001() {
    let (_dir, mut s, _) = opened("missing");
    assert_eq!(error(&mut s, "l5").0, code::NOT_FOUND);
}

#[test]
fn nothing_open_is_1001() {
    let mut s = Session::new();
    assert_eq!(error(&mut s, "l1").0, code::NOT_FOUND);
}

#[test]
fn an_https_link_returns_the_url_and_sets_no_location() {
    let (_dir, mut s, base) = opened("https");
    let r = follow(&mut s, "l8");
    assert_eq!(r["kind"], "external");
    assert_eq!(r["url"], "https://example.org/x");
    assert!(r.get("location").is_none());
    assert_eq!(s.current_document().unwrap().path, p(&base, "main.md"));
}

#[test]
fn following_an_external_link_leaves_the_history_alone() {
    let (_dir, mut s, _) = opened("exthistory");
    let before = call(&mut s, "nav.history", json!({}));
    follow(&mut s, "l8");
    follow(&mut s, "l9");
    assert_eq!(call(&mut s, "nav.history", json!({})), before);
}

#[test]
fn a_mailto_link_is_external_and_a_line_suffix_is_not() {
    let (_dir, mut s, base) = opened("mailto");
    let r = follow(&mut s, "l9");
    assert_eq!(r["kind"], "external");
    assert_eq!(r["url"], "mailto:a@b.c");
    let r = follow(&mut s, "l10");
    assert_eq!(r["kind"], "location");
    assert_eq!(at(&r["location"]), (p(&base, "other.md"), 2));
}

/// A project whose `main.md` links to a directory, a binary, a PNG, a
/// JPEG the header parser cannot read, and a PNG with no header at all.
fn kinds(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-kinds-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("sub")).unwrap();
    fs::write(base.join("sub/inner.md"), "# Inner\n").unwrap();
    fs::write(
        base.join("main.md"),
        "[dir](sub) [bin](blob.bin) [png](pic.png) [jpg](odd.jpg) [empty](empty.png)\n",
    )
    .unwrap();
    fs::write(base.join("blob.bin"), [0u8, 1, 2, 3]).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend(640u32.to_be_bytes());
    png.extend(480u32.to_be_bytes());
    png.extend([8, 6, 0, 0, 0]);
    fs::write(base.join("pic.png"), png).unwrap();
    fs::write(base.join("odd.jpg"), [0xFF, 0xD8, 0xFF, 0xD9]).unwrap();
    fs::write(base.join("empty.png"), b"").unwrap();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": base.join("main.md")}),
    );
    (temp, session, base)
}

#[test]
fn a_link_to_a_directory_opens_it_as_a_directory_document_and_pushes_history() {
    let (_dir, mut s, base) = kinds("dir");
    let r = follow(&mut s, "l1");
    assert_eq!(r["kind"], "directory");
    assert_eq!(r["location"]["path"], base.join("sub").to_str().unwrap());
    let doc = s.current_document().unwrap();
    assert_eq!(doc.kind, pathlamp_model::DocumentKind::Directory);
    assert_eq!(doc.path, base.join("sub").to_str().unwrap());
    let history = call(&mut s, "nav.history", json!({}));
    assert_eq!(history["entries"].as_array().unwrap().len(), 2);
    let back = call(&mut s, "nav.back", json!({}));
    assert_eq!(back["path"], base.join("main.md").to_str().unwrap());
}

#[test]
fn a_link_to_a_binary_file_is_refused_with_its_classification() {
    let (_dir, mut s, base) = kinds("binary");
    let e = s.dispatch("nav.follow", json!({"link": "l2"})).unwrap_err();
    assert_eq!(e.code(), code::NOT_PERMITTED);
    assert_eq!(e.kind(), "fs.binary_file");
    let data = serde_json::to_value(&e).unwrap();
    assert_eq!(data["data"]["text"], false);
    assert_eq!(data["data"]["document_kind"], "binary");
    assert_eq!(
        data["data"]["path"],
        base.join("blob.bin").to_str().unwrap()
    );
    assert_eq!(s.current_document().unwrap().path, p(&base, "main.md"));
}

#[test]
fn a_link_to_a_png_reports_its_path_and_size_and_opens_nothing() {
    let (_dir, mut s, base) = kinds("png");
    let r = follow(&mut s, "l3");
    assert_eq!(
        r,
        json!({"kind": "image", "path": base.join("pic.png").to_str().unwrap(),
               "width": 640, "height": 480})
    );
    assert_eq!(s.current_document().unwrap().path, p(&base, "main.md"));
}

#[test]
fn an_image_whose_header_cannot_be_parsed_has_a_path_and_no_dimensions() {
    let (_dir, mut s, base) = kinds("jpg");
    for link in ["l4", "l5"] {
        let r = follow(&mut s, link);
        assert_eq!(r["kind"], "image");
        assert!(
            r["path"]
                .as_str()
                .unwrap()
                .starts_with(base.to_str().unwrap())
        );
        assert!(r.get("width").is_none());
        assert!(r.get("height").is_none());
    }
}
