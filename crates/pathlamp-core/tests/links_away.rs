//! Showing a document looks through no link in the project that leads to
//! another server: the detection of links in its text, at the opening
//! and at each new revision, `doc.links` with `check`, the project's `.git`
//! and its `tags`. A link that the reader follows opens as before.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;
mod sym_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use links_away::{Place, SHARE, Watched, link_to, link_to_share};
use pathlamp_core::Session;
use serde_json::{Value, json};
use sym_support::{Scratch, call, index_root, project, write};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

const THERE: &str = "# There\n\n## Usage\n";

/// A project with `docs/there.md`, `docs/near`, a link that stays, and
/// `docs/l`, one that leads away, both to a place with `x.md`; and a
/// document.
struct Desk {
    place: Place,
    document: String,
    watched: Arc<Watched>,
}

impl Desk {
    fn new(text: &str) -> Desk {
        let place = Place::new();
        place.directory(".git");
        place.write("docs/there.md", THERE);
        place.write("docs/real/x.md", THERE);
        link_to(&place.dir.join("docs/near"), "real");
        let l = place.dir.join("docs/l");
        place.write(link_to_share(&l).join("x.md"), THERE);
        let document = place.write("notes.md", text);
        Desk {
            document: document.to_str().unwrap().to_owned(),
            watched: Arc::new(Watched::new(&[&l])),
            place,
        }
    }

    /// A session with the document open.
    fn session(&self) -> Session {
        let mut session = Session::new();
        session.set_sight(self.watched.sight());
        call(&mut session, "doc.open", json!({"path": self.document}));
        session
    }
}

const MENTIONS: &str = "See `docs/l/x.md` and docs/l/x.md:3 there.\n\n\
                        See docs/near/x.md and docs/there.md here.\n";

const HERE: [&str; 2] = ["docs/near/x.md", "docs/there.md"];

fn implicit(result: &Value) -> Vec<&str> {
    let links = result["links"].as_array().unwrap().iter();
    links
        .filter(|link| link["kind"] == "implicit-path")
        .map(|link| link["target"].as_str().unwrap())
        .collect()
}

// Links that are found in the text.

#[test]
fn a_path_through_a_link_that_leads_away_is_no_link_at_the_opening() {
    let desk = Desk::new(MENTIONS);
    let mut session = desk.session();
    for params in [json!({}), json!({"path": desk.document})] {
        let result = call(&mut session, "doc.links", params.clone());
        desk.watched
            .assert_no_contact(&format!("doc.links {params}"));
        assert_eq!(implicit(&result), HERE, "{params}");
    }
}

/// The links of the open document as a client with a loop gets them: from
/// the job.
fn links_by_the_job(session: &mut Session, woken: &mpsc::Receiver<()>) -> Value {
    let first = call(session, "doc.links", json!({}));
    assert_eq!(first["complete"], false);
    loop {
        woken.recv_timeout(WAIT).expect("the job ends");
        session.collect_jobs();
        let result = call(session, "doc.links", json!({}));
        if result["complete"] == true {
            return result;
        }
    }
}

#[test]
fn nor_is_it_one_at_a_new_revision() {
    let desk = Desk::new(MENTIONS);
    let mut session = desk.session();
    let (send, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = send.send(());
    });
    let opened = links_by_the_job(&mut session, &woken);
    desk.watched.assert_no_contact("the job at the opening");
    assert_eq!(implicit(&opened), HERE);

    fs::write(&desk.document, format!("Again.\n\n{MENTIONS}")).unwrap();
    call(&mut session, "doc.reload", json!({"path": desk.document}));
    let reloaded = links_by_the_job(&mut session, &woken);
    desk.watched
        .assert_no_contact("the job at the new revision");
    assert_eq!(implicit(&reloaded), HERE);
}

// Links that are written.

const WRITTEN: &str = "[a](docs/l/x.md) [b](docs/l/x.md#usage) [c](docs/l/none.md)\n\n\
                       [d](docs/near/x.md) [e](docs/near/x.md#none) [f](docs/there.md#usage)\n";

#[test]
fn check_says_unchecked_of_a_target_behind_a_link_that_leads_away() {
    let desk = Desk::new(WRITTEN);
    let mut session = desk.session();
    let result = call(&mut session, "doc.links", json!({"check": true}));
    desk.watched.assert_no_contact("doc.links check=true");
    let links = result["links"].as_array().unwrap();
    assert_eq!(links.len(), 6);
    for link in &links[..3] {
        assert_eq!(link["unchecked"], true, "{link}");
        assert!(link.get("broken").is_none(), "{link}");
    }
    for (link, broken) in links[3..].iter().zip([false, true, false]) {
        assert!(link.get("unchecked").is_none(), "{link}");
        assert_eq!(link["broken"], broken, "{link}");
    }
}

#[test]
fn guard_a_link_that_is_followed_opens_what_it_leads_to() {
    let desk = Desk::new(WRITTEN);
    let real = desk.place.dir.join("docs").join(SHARE).join("x.md");
    for (link, path, line) in [
        ("l1", &real, 1),
        ("l2", &real, 3),
        ("l4", &desk.place.dir.join("docs/real/x.md"), 1),
    ] {
        let mut session = desk.session();
        let followed = call(&mut session, "nav.follow", json!({"link": link}));
        assert_eq!(followed["kind"], "location", "{followed}");
        let location = &followed["location"];
        assert_eq!(location["path"], path.to_str().unwrap(), "{link}");
        assert_eq!(location["pos"]["line"], line, "{link}");
    }
}

// The project.

/// `src/deep/only.md` is found by the end of its path among the files of
/// the project, so only when that begins at the `.git`.
#[test]
fn a_git_that_leads_away_is_not_looked_at_and_the_project_is_there() {
    let place = Place::new();
    let document = place.write("p/docs/notes.md", "See deep/only.md here.\n");
    place.write("p/src/deep/only.md", THERE);
    let git = place.dir.join("p/.git");
    link_to_share(&git);
    let watched = Arc::new(Watched::new(&[&git]));
    let mut session = Session::new();
    session.set_sight(watched.sight());
    call(&mut session, "doc.open", json!({"path": document}));
    let result = call(&mut session, "doc.links", json!({}));
    watched.assert_no_contact("doc.links");
    assert_eq!(implicit(&result), ["src/deep/only.md"], "{result}");
}

// `tags`.

const SOURCE: &str = "\nfn far() {}\n";

/// By pattern and by line number.
const ADDRESSES: [&str; 2] = ["/^fn far() {}$/", "2"];

fn tags(file: &str, address: &str) -> String {
    format!("!_TAG_FILE_SORTED\t1\t//\nfar\t{file}\t{address};\"\tf\n")
}

/// A session with the project indexed, which looks as `watched` does.
fn indexed(scratch: &Scratch, root: &Path, watched: &Arc<Watched>) -> Session {
    let mut session = scratch.session();
    session.set_sight(watched.sight());
    index_root(&mut session, root);
    session
}

#[track_caller]
fn assert_not_found(session: &mut Session, watched: &Watched, what: &str) {
    let answer = session.dispatch("sym.definition", json!({"name": "far"}));
    watched.assert_no_contact(what);
    let error = answer.expect_err(what);
    assert_eq!(error.kind(), "sym.not_found", "{what}");
}

fn project_of(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = project(&scratch);
    (scratch, root)
}

#[test]
fn a_tags_file_that_leads_away_gives_nothing() {
    for address in ADDRESSES {
        let (scratch, root) = project_of("links-away-tags");
        write(&root, "lib/ten.txt", SOURCE);
        let link = root.join("tags");
        fs::write(link_to_share(&link), tags("lib/ten.txt", address)).unwrap();
        let watched = Arc::new(Watched::new(&[&link]));
        let mut session = indexed(&scratch, &root, &watched);
        assert_not_found(&mut session, &watched, address);
    }
}

#[test]
fn a_file_of_a_tags_file_behind_a_link_that_leads_away_is_not_looked_at() {
    for address in ADDRESSES {
        let (scratch, root) = project_of("links-away-tagged");
        let link = root.join("l");
        fs::create_dir(link_to_share(&link)).unwrap();
        fs::write(link.join("ten.txt"), SOURCE).unwrap();
        write(&root, "tags", &tags("l/ten.txt", address));
        let watched = Arc::new(Watched::new(&[&link]));
        let mut session = indexed(&scratch, &root, &watched);
        assert_not_found(&mut session, &watched, address);
    }
}

#[test]
fn guard_a_tags_file_and_a_file_of_it_by_links_that_stay_are_read() {
    for address in ADDRESSES {
        let (scratch, root) = project_of("links-away-tags-near");
        write(&root, "real/ten.txt", SOURCE);
        link_to(&root.join("near"), "real");
        write(&root, "real/tags", &tags("near/ten.txt", address));
        link_to(&root.join("tags"), "real/tags");
        let mut session = indexed(&scratch, &root, &Arc::new(Watched::default()));
        let found = call(&mut session, "sym.definition", json!({"name": "far"}));
        let candidates = found["candidates"].as_array().unwrap();
        assert_eq!(candidates.len(), 1, "{address}: {found}");
    }
}
