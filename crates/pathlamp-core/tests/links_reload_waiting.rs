//! An ask of `doc.links` that waits for the job that looks at the text
//! before: what becomes of it when that job is cancelled or fails, when
//! another document is current by then, and when implicit links are off
//! (release 5, links-after-a-reload-while-looked-for).

mod links_reload_common;

use links_reload_common::*;
use serde_json::json;

#[test]
fn an_ask_is_carried_out_also_when_another_document_is_current_by_then() {
    let mut script = Script::looking();
    let path = script.call("doc.info", json!({}))["path"].clone();
    let revision = script.reload(NEW);
    script.ask();
    script.call("help.open", json!({}));
    assert_ne!(script.call("doc.info", json!({}))["path"], path);
    script.gate.open();
    script.run_to_the_end();
    assert_eq!(script.done().last(), Some(&(revision, 2)));
    script.call("doc.open", json!({ "path": path }));
    assert_complete_with(&script.ask(), &["docs/second.md", "docs/first.md"]);
}
