//! A listing shows a link to another server as a link that says where it
//! leads, and does not look at what is there; neither does the preview, the
//! next file or the completion of a path. `dir.enter` opens it as before.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use links_away::{Place, SHARE, Watched, link_to, link_to_share};
use pathlamp_command::{Error, code};
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

/// A directory with `a.md` and `z.md`, and between them what a test puts
/// there; and what the links lead to, in a directory that a listing
/// without hidden files does not show.
struct Desk {
    place: Place,
    watched: Watched,
}

impl Desk {
    fn new() -> Desk {
        let place = Place::new();
        place.write("a.md", "# A\n");
        place.write("z.md", "# Z\n");
        place.write(".real/dir/x.md", "# X\n");
        place.write(".real/file.md", "# File\n");
        Desk {
            place,
            watched: Watched::default(),
        }
    }

    /// Makes `name` a link that leads away, to `real` here.
    fn away(&self, name: &str, real: &str) -> PathBuf {
        let link = self.place.dir.join(name);
        // By way of the share's name, for a link that says just that.
        let share = self.place.dir.join(SHARE);
        let _ = fs::remove_file(&share);
        link_to(&link, SHARE);
        link_to(&share, self.place.dir.join(".real").join(real));
        link
    }

    fn session(self) -> (Session, Place, Arc<Watched>) {
        let watched = Arc::new(self.watched);
        let mut session = Session::new();
        session.set_sight(watched.sight());
        (session, self.place, watched)
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The entry `name` of `fs.list`.
#[track_caller]
fn listed(session: &mut Session, place: &Place, name: &str) -> Value {
    let list = call(session, "fs.list", json!({"path": place.dir}));
    let entries = list["entries"].as_array().unwrap();
    let entry = entries.iter().find(|entry| entry["name"] == name);
    entry.unwrap_or_else(|| panic!("no {name}: {list}")).clone()
}

/// The entry is a link that says where it leads, and has nothing of what is
/// there.
#[track_caller]
fn assert_says_where(entry: &Value) {
    assert_eq!(entry["kind"], "symlink", "{entry}");
    assert_eq!(entry["error"]["code"], 1003, "{entry}");
    let message = entry["error"]["message"].as_str().unwrap();
    assert!(message.contains(SHARE), "{message}");
    for of_the_file in ["size", "mtime"] {
        assert!(entry.get(of_the_file).is_none(), "{entry}");
    }
}

// The listing.

#[test]
fn a_link_that_leads_away_is_listed_as_a_link_that_says_where() {
    for real in ["dir", "file.md"] {
        let desk = Desk::new();
        let link = desk.away("m", real);
        let (mut session, place, watched) = desk.session();
        assert_says_where(&listed(&mut session, &place, "m"));
        assert_says_where(&call(&mut session, "fs.stat", json!({"path": link})));
        watched.assert_no_contact(real);
    }
}

/// A link that cannot be read says that, and not that it leads to a server.
#[test]
fn a_link_that_nobody_can_read_is_listed_with_that() {
    let mut desk = Desk::new();
    let link = desk.place.dir.join("m");
    link_to(&link, ".real/file.md");
    desk.watched = Watched::default().with_unreadable(&link);
    let (mut session, place, _) = desk.session();
    let entry = listed(&mut session, &place, "m");
    assert_eq!(entry["kind"], "symlink", "{entry}");
    assert_eq!(entry["error"]["code"], 1003, "{entry}");
    let message = entry["error"]["message"].as_str().unwrap();
    assert!(message.contains("cannot tell where it leads"), "{message}");
    assert!(!message.contains("server"), "{message}");
}

/// What a link says is a text from the disk like any other.
#[test]
fn where_a_link_leads_is_said_without_control_characters() {
    let desk = Desk::new();
    link_to(&desk.place.dir.join("m"), "\\\\srv\\sh\u{1b}[2Jare\u{202e}");
    let (mut session, place, _) = desk.session();
    let entry = listed(&mut session, &place, "m");
    let message = entry["error"]["message"].as_str().unwrap();
    assert!(message.contains(r"\\srv\sh"), "{message}");
    assert!(!message.contains(['\u{1b}', '\u{202e}']), "{message:?}");
}

/// The entry of a directory that `dir.open` shows: no directory to expand,
/// and sorted among the files.
#[test]
fn a_link_that_leads_away_to_a_directory_is_no_directory_of_the_document() {
    let desk = Desk::new();
    let link = desk.away("m", "dir");
    let (mut session, place, watched) = desk.session();
    call(&mut session, "dir.open", json!({"path": place.dir}));
    let text = call(&mut session, "doc.text", json!({}));
    let lines: Vec<&str> = text["text"].as_str().unwrap().lines().collect();
    let at = lines.iter().position(|line| line.starts_with('m'));
    let before = lines.iter().position(|line| line.starts_with("a.md"));
    assert!(at > before, "{lines:?}");
    assert!(!lines[at.unwrap()].starts_with("m/"), "{lines:?}");
    let error = session.dispatch("dir.expand", json!({"path": link}));
    assert_eq!(error.unwrap_err().code(), code::NOT_FOUND);
    watched.assert_no_contact("dir.open and dir.expand");
}

/// One more look for each link, and none for what is no link: a large
/// directory is listed as fast as before.
#[test]
fn a_listing_asks_only_where_its_links_lead() {
    let desk = Desk::new();
    for n in 0..100 {
        desk.place.write(format!("file{n}.md"), "");
        desk.place.directory(&format!("dir{n}"));
    }
    let mut links = Vec::new();
    for name in ["m", "n"] {
        let link = desk.place.dir.join(name);
        link_to(&link, r"\\srv\other");
        links.push(link);
    }
    let (mut session, place, watched) = desk.session();
    call(&mut session, "fs.list", json!({"path": place.dir}));
    let mut asked = watched.asked();
    asked.sort();
    asked.dedup();
    assert_eq!(asked, links);
}

#[test]
fn guard_links_that_stay_are_listed_as_before() {
    let desk = Desk::new();
    let dir = &desk.place.dir;
    link_to(&dir.join("d"), ".real/dir");
    link_to(&dir.join("f.md"), ".real/file.md");
    link_to(&dir.join("gone"), "nowhere");
    let (mut session, place, _) = desk.session();
    let entry = listed(&mut session, &place, "d");
    assert_eq!(entry["kind"], "symlink");
    assert!(entry.get("error").is_none(), "{entry}");
    let entry = listed(&mut session, &place, "f.md");
    assert_eq!(entry["size"], 7, "{entry}");
    let entry = listed(&mut session, &place, "gone");
    assert_eq!(entry["error"]["code"], 1001, "{entry}");

    call(&mut session, "dir.open", json!({"path": place.dir}));
    let text = call(&mut session, "doc.text", json!({}));
    let first = text["text"].as_str().unwrap().lines().next().unwrap();
    assert!(first.starts_with("d/"), "a directory comes first: {first}");
    call(
        &mut session,
        "dir.expand",
        json!({"path": place.dir.join("d")}),
    );
}

// The preview.

/// The preview of the entry `mm…` of the open directory.
fn preview(session: &mut Session, place: &Place) -> Result<Value, Error> {
    let delay = json!({"name": "dir.preview_delay", "value": 0});
    call(session, "config.set", delay);
    call(session, "dir.open", json!({"path": place.dir}));
    call(
        session,
        "dir.find",
        json!({"text": "mm", "direction": "next"}),
    );
    let line = call(session, "session.info", json!({}))["location"]["pos"]["line"].clone();
    let text = call(session, "doc.text", json!({}));
    let mut lines = text["text"].as_str().unwrap().lines();
    let line = lines.nth(line.as_u64().unwrap() as usize - 1).unwrap();
    assert!(line.starts_with("mm"), "the cursor is on {line}");
    let handle = call(session, "dir.preview", json!({}));
    let job = handle_job(&handle).unwrap().to_owned();
    session.wait_job(&job, Some(WAIT))
}

#[test]
fn the_preview_says_where_a_link_that_leads_away_does() {
    for (name, real) in [("mm", "dir"), ("mm.md", "file.md"), ("mm.png", "file.md")] {
        let desk = Desk::new();
        desk.away(name, real);
        let (mut session, place, watched) = desk.session();
        let answer = preview(&mut session, &place);
        watched.assert_no_contact("dir.preview");
        let error = answer.expect_err(name);
        assert_eq!(error.code(), code::NOT_PERMITTED, "{error:?}");
        assert_eq!(error.kind(), "doc.unreadable", "{error:?}");
        assert!(error.message().contains(SHARE), "{error:?}");
    }
}

/// The listing is older than the link.
#[test]
fn the_preview_looks_again_whether_an_entry_leads_away() {
    let desk = Desk::new();
    let file = desk.place.write("mm.md", "# M\n");
    let (mut session, place, _) = desk.session();
    session.hold_preview({
        let (link, real) = (file.clone(), place.dir.join(".real/file.md"));
        move || {
            fs::remove_file(&link).unwrap();
            fs::rename(&real, link_to_share(&link)).unwrap();
        }
    });
    let answer = preview(&mut session, &place);
    assert_eq!(answer.unwrap_err().kind(), "doc.unreadable");
}

#[test]
fn guard_the_preview_of_a_link_that_stays_is_of_what_it_leads_to() {
    for (real, kind) in [(".real/dir", "directory"), (".real/file.md", "document")] {
        let desk = Desk::new();
        link_to(&desk.place.dir.join("mm"), real);
        let (mut session, place, _) = desk.session();
        assert_eq!(preview(&mut session, &place).unwrap()["kind"], kind);
    }
}

// The next file.

fn step(session: &mut Session, place: &Place, from: &str, direction: &str) -> PathBuf {
    let from = place.dir.join(from);
    call(session, "doc.open", json!({"path": from}));
    let result = call(session, "dir.sibling", json!({"direction": direction}));
    PathBuf::from(result["location"]["path"].as_str().unwrap())
}

#[test]
fn the_next_file_is_none_behind_a_link_that_leads_away() {
    let desk = Desk::new();
    desk.away("m.md", "file.md");
    let (mut session, place, watched) = desk.session();
    for (from, direction, to) in [("a.md", "next", "z.md"), ("z.md", "prev", "a.md")] {
        let arrived = step(&mut session, &place, from, direction);
        assert_eq!(arrived, place.dir.join(to), "{direction}");
    }
    watched.assert_no_contact("dir.sibling");
}

#[test]
fn guard_the_next_file_may_be_a_link_that_stays() {
    let desk = Desk::new();
    link_to(&desk.place.dir.join("m.md"), ".real/file.md");
    let (mut session, place, _) = desk.session();
    let arrived = step(&mut session, &place, "a.md", "next");
    assert_eq!(arrived, place.dir.join(".real/file.md"));
}

// The completion of a path.

fn completed(session: &mut Session, place: &Place, typed: &str) -> Value {
    let document = place.dir.join("a.md");
    call(session, "doc.open", json!({"path": document}));
    let line = format!("doc.open path={typed}");
    let params = json!({"line": line, "cursor": line.len()});
    call(session, "prompt.complete", params)["candidates"].clone()
}

#[test]
fn completion_takes_a_link_that_leads_away_for_no_directory() {
    let desk = Desk::new();
    desk.away("m", "dir");
    let (mut session, place, watched) = desk.session();
    let candidates = completed(&mut session, &place, "m");
    assert_eq!(candidates, json!(["m"]));
    let candidates = completed(&mut session, &place, "m/");
    assert_eq!(candidates, json!([]), "what is behind it");
    watched.assert_no_contact("prompt.complete");
}

#[test]
fn guard_completion_goes_on_through_a_link_that_stays() {
    let desk = Desk::new();
    link_to(&desk.place.dir.join("m"), ".real/dir");
    let (mut session, place, _) = desk.session();
    let candidates = completed(&mut session, &place, "m");
    assert_eq!(candidates, json!(["m/"]));
    let candidates = completed(&mut session, &place, "m/");
    assert_eq!(candidates, json!(["m/x.md"]));
}

// The entry that the reader opens.

#[test]
fn guard_entering_a_link_that_leads_away_opens_what_it_leads_to() {
    for (name, real) in [("mm", "dir"), ("mm.md", "file.md")] {
        let desk = Desk::new();
        desk.away(name, real);
        let (mut session, place, _) = desk.session();
        call(&mut session, "dir.open", json!({"path": place.dir}));
        call(
            &mut session,
            "dir.find",
            json!({"text": name, "direction": "next"}),
        );
        let entered = call(&mut session, "dir.enter", json!({}));
        let path = place.dir.join(".real").join(real);
        assert_eq!(entered["location"]["path"], path.to_str().unwrap());
    }
}
