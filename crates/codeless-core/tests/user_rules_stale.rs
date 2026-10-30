//! A highlighting job that finished under the old rules but was not
//! collected when `config.reload` ran leaves nothing behind.

use std::fs;
use std::sync::mpsc;
use std::time::Duration;

use codeless_core::Session;
use codeless_core::config_files::{ConfigSpec, load};
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_job_finished_but_not_collected_when_the_rules_are_renewed_leaves_only_the_new_rules_symbols() {
    let dir = std::env::temp_dir().join(format!("codeless-rules-stale-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("rules")).unwrap();
    let spec = ConfigSpec {
        file: Some(dir.join("config.toml")),
        ..ConfigSpec::default()
    };
    let mut session = Session::with_config(&[], load(spec));
    session.set_cache_dir(None);
    let events = session.registry().bus().subscribe("sym.upgraded");
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    let path = format!(
        "{}/../../fixtures/code/symbols.rs",
        env!("CARGO_MANIFEST_DIR")
    );
    call(&mut session, "doc.open", json!({"path": path}));
    call(&mut session, "sym.outline", json!({}));
    woken
        .recv_timeout(Duration::from_secs(30))
        .expect("the worker finished");

    fs::write(
        dir.join("rules/rust.toml"),
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n",
    )
    .unwrap();
    call(&mut session, "config.reload", json!({}));
    let jobs = call(&mut session, "job.list", json!({}));
    let started = jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|j| j["command"] == "doc.highlight")
        .unwrap()["job"]
        .as_str()
        .unwrap()
        .to_owned();
    session.collect_jobs();
    session
        .wait_job(&started, Some(Duration::from_secs(30)))
        .unwrap();
    assert_eq!(
        events.try_iter().count(),
        1,
        "sym.upgraded for the new rules only"
    );
    let outline = call(&mut session, "sym.outline", json!({}));
    assert_eq!(outline["symbols"].as_array().unwrap().len(), 6, "{outline}");
    let _ = fs::remove_dir_all(&dir);
}
