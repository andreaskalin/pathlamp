//! What the released 0.2.2 left behind is read as it was: a configuration
//! with every setting of its reference, a profile, key bindings, declared
//! commands, rule files, and the state of a project.
//!
//! The configuration lies in `upgrade_from_0_2_2/`, as a user of 0.2.2
//! would have written it. The state holds paths, so the test writes it,
//! byte for byte in the format of 0.2.2 and under the names it gave the
//! files. **Do not bring either up to date**: they are what an older
//! version wrote.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{Value, json};

/// The configuration directory of the user of 0.2.2.
const CONFIG: &[(&str, &str)] = &[
    ("base.toml", include_str!("upgrade_from_0_2_2/base.toml")),
    (
        "config.toml",
        include_str!("upgrade_from_0_2_2/config.toml"),
    ),
    (
        "editors.toml",
        include_str!("upgrade_from_0_2_2/editors.toml"),
    ),
    (
        "profiles/work.toml",
        include_str!("upgrade_from_0_2_2/profiles/work.toml"),
    ),
    (
        "rules/awk.toml",
        include_str!("upgrade_from_0_2_2/rules/awk.toml"),
    ),
    (
        "queries/rust/tags.scm",
        include_str!("upgrade_from_0_2_2/queries/rust/tags.scm"),
    ),
];

/// The name 0.2.2 gave the files of the project at `root`: 64-bit FNV-1a
/// of the path's bytes and then `0xff`.
fn name_of_0_2_2(root: &Path) -> String {
    let bytes = root.as_os_str().as_encoded_bytes();
    let hash = bytes
        .iter()
        .chain(&[0xff])
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("{hash:016x}")
}

/// A project, and the configuration, state and cache that 0.2.2 left.
struct Upgraded {
    project: PathBuf,
    config: PathBuf,
    state: PathBuf,
    cache: PathBuf,
    _dir: tempfile::TempDir,
}

impl Upgraded {
    fn new() -> Upgraded {
        let dir = tempfile::Builder::new().prefix("cl-up-").tempdir().unwrap();
        let root = pathlamp_platform::paths::canonicalize(dir.path()).unwrap();
        let this = Upgraded {
            project: root.join("proj"),
            config: root.join("config"),
            state: root.join("state"),
            cache: root.join("cache"),
            _dir: dir,
        };
        for sub in [".git", "docs"] {
            fs::create_dir_all(this.project.join(sub)).unwrap();
        }
        fs::write(this.project.join("README.md"), "# Title\n\nTODO\n").unwrap();
        fs::write(this.project.join("src.rs"), "fn helper() {}\n").unwrap();
        for (name, text) in CONFIG {
            let file = this.config.join("pathlamp").join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        this
    }

    /// The path of `name` in the project, as a JSON string holds it.
    fn quoted(&self, name: &str) -> String {
        let path = self.project.join(name);
        serde_json::to_string(path.to_str().unwrap()).unwrap()
    }

    fn state_file(&self, kind: &str) -> PathBuf {
        let name = format!("{}.json", name_of_0_2_2(&self.project));
        self.state.join("pathlamp").join(kind).join(name)
    }

    fn keep(&self, kind: &str, text: &str) {
        let file = self.state_file(kind);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// `pathlamp run ARGS` in the project, which must succeed and have
    /// nothing to say on standard error.
    fn run(&self, args: &[&str]) -> Value {
        let mut command = common::pathlamp();
        command
            .arg("run")
            .args(args)
            .current_dir(&self.project)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_STATE_HOME", &self.state)
            .env("XDG_CACHE_HOME", &self.cache)
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null());
        let output = command.output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {stderr}");
        assert_eq!(stderr, "", "{args:?}");
        serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stdout)))
    }
}

#[test]
fn every_setting_of_0_2_2_has_the_value_the_user_gave_it() {
    let listed = Upgraded::new().run(&["config.list"]);
    let value = |name: &str| {
        let options = listed["options"].as_array().unwrap();
        let option = options.iter().find(|option| option["name"] == name);
        option.unwrap_or_else(|| panic!("no option {name}"))["value"].clone()
    };
    for (name, expected) in [
        ("changes.limit", json!(300)),
        ("clipboard", json!("osc52+native")),
        ("dir.preview_blocks", json!(20)),
        ("dir.preview_delay", json!(200)),
        ("editor.command", json!("hx")),
        ("format.auto", json!("always")),
        ("format.auto_min_line", json!(500)),
        ("format.copy", json!("shown")),
        ("format.max_line", json!(100_000)),
        ("format.outline_depth", json!(5)),
        ("git.marks", json!(false)),
        ("hooks.rate_limit", json!(5)),
        ("keys.profile", json!("emacs")),
        ("nav.external_command", json!("xdg-open")),
        ("nav.external_open", json!("command")),
        ("nav.implicit_links", json!(false)),
        ("profile", json!(["work"])),
        ("search.case", json!("sensitive")),
        ("search.history_size", json!(50)),
        ("search.max_file_size", json!(33_554_432)),
        ("search.result_cap", json!(20_000)),
        ("source.long_line_threshold", json!(200_000)),
        ("tabs.width", json!(8)),
        ("term.alternate_screen", json!(false)),
        ("term.mouse", json!("never")),
        ("term.quit_if_one_screen", json!(false)),
        ("tui.breadcrumbs", json!(false)),
        ("tui.copy_on_select", json!(true)),
        ("view.code_line_numbers", json!(true)),
        ("view.join_lines", json!(false)),
        ("view.line_numbers", json!(true)),
        ("view.raw_control", json!(true)),
        ("view.title", json!(false)),
        ("view.wrap", json!(false)),
    ] {
        assert_eq!(value(name), expected, "{name}");
    }
}

#[test]
fn the_key_bindings_of_0_2_2_are_in_effect() {
    let upgraded = Upgraded::new();
    for (context, keys, command) in [
        ("document", "ctrl-j", "view.scroll unit=line count=5"),
        ("document", "g x", "view.goto target=line value=1"),
        // The user's own `S` stays, over the key that sends.
        ("document", "S", "search.filter_lines pattern=fn"),
        ("document", "& &", "search.filter_lines pattern=TODO"),
        ("document", "g s", "user.send template=review"),
        ("document", "g c", "user.send_zellij template=refactor"),
        ("document", "g w", "user.word_count"),
        ("toc", "x", "toc.collapse"),
        ("dir", "x", "dir.up"),
        ("results", "x", "nav.back"),
        ("prompt", "ctrl-t", "prompt.abort"),
        ("pick", "ctrl-u", "prompt.abort"),
        ("hints", "ctrl-t", "hints.cancel"),
        ("ask", "z", "view.answer value=no"),
        ("select", "c", "sel.yank target=selection"),
        ("help", "x", "nav.back"),
        ("cursor", "z", "sel.clear"),
    ] {
        let context_of = format!("context={context}");
        let effective = upgraded.run(&["keys.effective", &context_of]);
        let bindings = effective["bindings"].as_array().unwrap();
        let bound = bindings.iter().find(|binding| binding["keys"] == keys);
        let bound = bound.unwrap_or_else(|| panic!("{context}: {keys} is not bound"));
        assert_eq!(bound["command"], command, "{context}: {keys}");
        assert_eq!(bound["origin"], "user", "{context}: {keys}");
    }
    assert_eq!(upgraded.run(&["keys.lint"])["errors"], json!([]));
}

#[test]
fn the_commands_and_rules_of_0_2_2_are_in_effect() {
    let upgraded = Upgraded::new();
    let ran = upgraded.run(&["user.word_count", "--wait"]);
    assert!(
        ran["status"].as_str().unwrap().starts_with("git version"),
        "{ran}"
    );
    let awk = upgraded.run(&["sym.rules", "language=awk"]);
    assert_eq!(awk["rules"], CONFIG[4].1);
    if cfg!(feature = "tree-sitter") {
        let rust = upgraded.run(&["sym.rules", "language=rust"]);
        assert_eq!(rust["query"], CONFIG[5].1);
    }
}

#[test]
fn the_bookmarks_visited_files_and_searches_of_0_2_2_are_as_they_were() {
    let upgraded = Upgraded::new();
    let (docs, readme, source) = (
        upgraded.quoted("docs"),
        upgraded.quoted("README.md"),
        upgraded.quoted("src.rs"),
    );
    upgraded.keep(
        "bookmarks",
        &format!(r#"{{"docs":{docs},"main":{source},"å ö":{readme}}}"#),
    );
    upgraded.keep(
        "visited",
        &format!(
            r#"[{{"path":{source},"last_visited_at":1798705026}},{{"path":{readme},"last_visited_at":1798705000}}]"#
        ),
    );
    upgraded.keep(
        "search-history",
        r#"[{"pattern":"alpha","mode":"plain","case":"sensitive","word":false,"scope":"subtree","path":"docs","ignore":false,"at":1798705025},{"pattern":"TODO","mode":"regex","case":"smart","word":true,"scope":"types","types":["md"],"ignore":true,"at":1798705020}]"#,
    );

    let bookmarks = upgraded.run(&["bookmark.list"]);
    let expected = [("docs", "docs"), ("main", "src.rs"), ("å ö", "README.md")];
    let expected: Vec<Value> = expected
        .iter()
        .map(|(name, path)| {
            json!({"name": name, "path": upgraded.project.join(path), "stale": false})
        })
        .collect();
    assert_eq!(bookmarks["bookmarks"], json!(expected));

    let visited = upgraded.run(&["nav.visited"]);
    assert_eq!(
        visited["entries"],
        json!([
            {"path": upgraded.project.join("src.rs"), "last_visited_at": 1_798_705_026},
            {"path": upgraded.project.join("README.md"), "last_visited_at": 1_798_705_000},
        ])
    );

    let history = upgraded.run(&["search.history"]);
    assert_eq!(
        history["entries"],
        json!([
            {"index": 0, "pattern": "alpha", "mode": "plain", "case": "sensitive",
             "word": false, "scope": "subtree", "path": "docs", "ignore": false,
             "at": 1_798_705_025},
            {"index": 1, "pattern": "TODO", "mode": "regex", "case": "smart",
             "word": true, "scope": "types", "types": ["md"], "ignore": true,
             "at": 1_798_705_020},
        ])
    );
    let recalled = upgraded.run(&["search.recall", "index=1", "--wait"]);
    assert_eq!(recalled["matches"], 1, "{recalled}");

    // What is written next is added to what was there.
    upgraded.run(&["bookmark.set", "name=new", "path=docs"]);
    let names = upgraded.run(&["bookmark.list"]);
    assert_eq!(names["bookmarks"].as_array().unwrap().len(), 4, "{names}");
}

/// A symbol index is made again by another version. Until then the old
/// one is neither used nor touched, and the answer says it is not all.
#[test]
fn the_symbol_cache_of_0_2_2_is_left_alone_until_the_project_is_indexed_again() {
    let upgraded = Upgraded::new();
    let name = format!("{}.json", name_of_0_2_2(&upgraded.project));
    let file = upgraded.cache.join("pathlamp").join("index").join(name);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let kept = format!(
        r#"{{"version":2,"source":"tree-sitter/0.2.2/bcec4abed7a5cc53+scopes/0.2.2/36eb3516856f1050/long-line-200000","root":{},"files":{{}}}}"#,
        serde_json::to_string(upgraded.project.to_str().unwrap()).unwrap()
    );
    fs::write(&file, &kept).unwrap();

    let found = upgraded.run(&["sym.search", "name=helper"]);
    assert_eq!(found["complete"], false, "{found}");
    assert_eq!(fs::read_to_string(&file).unwrap(), kept);

    upgraded.run(&["sym.index", "--wait"]);
    let found = upgraded.run(&["sym.search", "name=helper"]);
    assert_eq!(found["complete"], true, "{found}");
    assert_eq!(found["symbols"].as_array().unwrap().len(), 1, "{found}");
}
