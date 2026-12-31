//! An open file that is replaced by a link to another server is not read
//! through the link: `doc.reload`, which the file watcher posts, reports it
//! as a file that is gone, and the document stays.
//!
//! The session reads paths as Windows does, on a Unix system, where such a
//! link leads to what is beside it, so that following it would show.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::sync::Arc;

use links_away::{Place, Watched, link_to, link_to_share};
use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn text(session: &mut Session) -> Value {
    call(session, "doc.text", json!({}))["text"].clone()
}

/// The file itself, and the directory that it is in.
#[test]
fn a_file_that_leads_away_by_now_is_as_one_that_is_gone() {
    for replaced in ["docs/a.md", "docs"] {
        let place = Place::new();
        let file = place.write("docs/a.md", "# Before\n");
        let mut session = Session::new();
        session.set_sight(Arc::new(Watched::default()).sight());
        call(&mut session, "doc.open", json!({"path": file}));
        let before = text(&mut session);

        let link = place.dir.join(replaced);
        fs::rename(&link, place.dir.join("before")).unwrap();
        let leads_to = link_to_share(&link);
        fs::create_dir_all(leads_to.parent().unwrap()).unwrap();
        fs::rename(place.dir.join("before"), &leads_to).unwrap();
        fs::write(&file, "# After\n").unwrap();

        // As the watcher asks, and as the reader does.
        for params in [json!({"path": file}), json!({})] {
            let answer = session.dispatch("doc.reload", params);
            let error = answer.expect_err(replaced);
            assert_eq!(error.kind(), "doc.not_found", "{replaced}: {error:?}");
            assert_eq!(text(&mut session), before, "{replaced}");
        }
    }
}

#[test]
fn guard_a_file_that_is_a_link_that_stays_by_now_is_read() {
    let place = Place::new();
    let file = place.write("a.md", "# Before\n");
    place.write("real.md", "# After\n");
    let mut session = Session::new();
    session.set_sight(Arc::new(Watched::default()).sight());
    call(&mut session, "doc.open", json!({"path": file}));
    fs::remove_file(&file).unwrap();
    link_to(&file, "real.md");
    call(&mut session, "doc.reload", json!({}));
    let after = text(&mut session);
    assert!(after.as_str().unwrap().contains("After"), "{after}");
}
