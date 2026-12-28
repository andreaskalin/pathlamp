//! `nav.follow` in a file that was markdown and is not after a reload
//! (release 5, document-shared-with-the-view): what was found in it while it
//! was is no link any more. The links are those that `doc.links` gives.

mod sym_support;

use pathlamp_core::Session;
use serde_json::{Value, json};
use sym_support::{Scratch, call, index_root, project, write};

/// Without an extension the text says what the file is.
const FILE: &str = "bare";

/// A session with a loop that shows [`FILE`], markdown with `text`, in an
/// indexed project, the links in it found by the job.
fn found_in(scratch: &Scratch, text: &str) -> Session {
    let root = project(scratch);
    write(&scratch.root(), "docs/first.md", "# First\n");
    write(&scratch.root(), "second.md", "# Second\n");
    write(&scratch.root(), FILE, text);
    let mut session = scratch.session();
    session.set_job_waker(|| {});
    index_root(&mut session, &root);
    let path = scratch.path(FILE);
    let info = call(&mut session, "doc.open", json!({ "path": path }));
    assert_eq!(info["kind"], "markdown");
    settle(&mut session);
    assert!(session.current_woven().is_some(), "the premise: found");
    session
}

/// Has the links of the current document found.
fn settle(session: &mut Session) {
    call(session, "doc.links", json!({}));
    for job in call(session, "job.list", json!({}))["jobs"]
        .as_array()
        .unwrap()
    {
        if job["state"] == "running" {
            let _ = session.wait_job(job["job"].as_str().unwrap(), None);
        }
    }
}

fn reload(session: &mut Session, scratch: &Scratch, text: &str, kind: &str) {
    write(&scratch.root(), FILE, text);
    assert_eq!(call(session, "doc.reload", json!({}))["kind"], kind);
    settle(session);
}

/// Where the link `l1` leads, and back again.
fn followed(session: &mut Session) -> String {
    let result = call(session, "nav.follow", json!({"link": "l1"}));
    call(session, "nav.back", json!({}));
    result["location"]["path"].as_str().unwrap().to_owned()
}

fn targets(session: &mut Session) -> Vec<Value> {
    let result = call(session, "doc.links", json!({}));
    let links = result["links"].as_array().unwrap().iter();
    links.map(|link| link["target"].clone()).collect()
}

fn assert_has_no_link(session: &mut Session, id: &str) {
    let error = session
        .dispatch("nav.follow", json!({ "link": id }))
        .unwrap_err();
    assert_eq!(error.kind(), "nav.no_link", "{id}: {error:?}");
}

#[test]
fn a_link_of_a_text_that_was_markdown_is_the_one_listed() {
    let scratch = Scratch::new("follow-now-text");
    let mut session = found_in(&scratch, "# Title\n\nsee second.md here\n");
    assert_eq!(followed(&mut session), scratch.path("second.md"));
    for words in ["x", "y", "z"] {
        let text = format!("{words} Titl\n\nsee second.md here [e](docs/first.md)\n");
        reload(&mut session, &scratch, &text, "text");
        assert_eq!(targets(&mut session), ["docs/first.md"]);
        assert_eq!(followed(&mut session), scratch.path("docs/first.md"));
        assert_has_no_link(&mut session, "l2");
    }
}

#[test]
fn a_link_of_a_source_that_was_markdown_is_the_one_listed() {
    let scratch = Scratch::new("follow-now-source");
    let mut session = found_in(&scratch, "# Title\n\nsee second.md here\n");
    for words in ["one", "two"] {
        let text = format!("#!/bin/sh\n\n{words} second.md [e](docs/first.md)\n");
        reload(&mut session, &scratch, &text, "source");
        assert_eq!(targets(&mut session), ["docs/first.md"]);
        assert_eq!(followed(&mut session), scratch.path("docs/first.md"));
        assert_has_no_link(&mut session, "l2");
    }
}

#[test]
fn a_symbol_found_while_it_was_markdown_is_no_link_any_more() {
    let scratch = Scratch::new("follow-now-no-symbol");
    let mut session = found_in(&scratch, "# T\n\nuse `dispatch` here\n");
    assert_eq!(targets(&mut session), ["sym:dispatch"]);
    for (start, kind) in [("xxT", "text"), ("yyT", "text"), ("#!/bin/sh", "source")] {
        let text = format!("{start}\n\nuse `dispatch` here\n");
        reload(&mut session, &scratch, &text, kind);
        assert!(targets(&mut session).is_empty());
        assert_has_no_link(&mut session, "l1");
    }
}

/// Markdown again, it has what is found in it then.
#[test]
fn markdown_again_it_has_its_own_links() {
    let scratch = Scratch::new("follow-markdown-again");
    let mut session = found_in(&scratch, "# Title\n\nsee second.md here\n");
    reload(
        &mut session,
        &scratch,
        "words\n\nsee second.md here\n",
        "text",
    );
    assert_has_no_link(&mut session, "l1");
    reload(
        &mut session,
        &scratch,
        "# Title\n\nnow docs/first.md\n",
        "markdown",
    );
    assert_eq!(followed(&mut session), scratch.path("docs/first.md"));
}
