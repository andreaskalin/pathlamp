//! A search of the files visited passes over one that leads to another
//! server by now, as it does over one that is gone.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use links_away::{Place, Watched, link_to, link_to_share};
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The number of files found when `docs/b.md` has been replaced by the link
/// that `make` makes, to a file that also matches.
fn found(make: impl FnOnce(&Path) -> PathBuf) -> usize {
    let place = Place::new();
    place.directory(".git");
    let mut session = Session::new();
    session.set_sight(Arc::new(Watched::default()).sight());
    for name in ["docs/a.md", "docs/b.md"] {
        let file = place.write(name, "needle\n");
        call(&mut session, "doc.open", json!({"path": file}));
    }
    let link = place.dir.join("docs/b.md");
    fs::rename(&link, place.dir.join("before")).unwrap();
    fs::rename(place.dir.join("before"), make(&link)).unwrap();

    let search = json!({"pattern": "needle", "scope": "visited"});
    let handle = call(&mut session, "search.tree", search);
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(WAIT)).unwrap();
    result["files"].as_array().unwrap().len()
}

#[test]
fn a_visited_file_that_leads_away_by_now_is_not_searched() {
    assert_eq!(found(link_to_share), 1);
}

#[test]
fn guard_one_that_is_a_link_that_stays_by_now_is_searched() {
    let near = |link: &Path| {
        link_to(link, "real.md");
        link.with_file_name("real.md")
    };
    assert_eq!(found(near), 2);
}
