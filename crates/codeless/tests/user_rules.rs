//! Rule files of the user's own, as a black box: `codeless run
//! sym.outline` and `codeless run sym.rules` with a configuration
//! directory of the test's own.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::Value;

const FUNCTIONS_ONLY: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n";

/// A configuration directory, `$XDG_CONFIG_HOME/codeless`, removed when
/// dropped.
struct Home {
    dir: PathBuf,
}

impl Home {
    fn new(name: &str) -> Home {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-ur-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("config/codeless/rules")).unwrap();
        Home { dir }
    }

    fn rules(&self, file: &str, text: &str) -> PathBuf {
        let path = self.dir.join("config/codeless/rules").join(file);
        fs::write(&path, text).unwrap();
        path
    }

    /// Writes `queries/<language>/tags.scm`.
    fn query(&self, language: &str, text: &str) -> PathBuf {
        let dir = self.dir.join("config/codeless/queries").join(language);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tags.scm");
        fs::write(&path, text).unwrap();
        path
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_codeless"))
            .arg("run")
            .args(args)
            .env_clear()
            .env("HOME", &self.dir)
            .env("XDG_CONFIG_HOME", self.dir.join("config"))
            .env("XDG_CACHE_HOME", self.dir.join("cache"))
            .env("LANG", "C.UTF-8")
            .output()
            .unwrap()
    }

    /// The result of `codeless run`, which must have succeeded.
    fn result(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn outline(home: &Home, fixture_name: &str) -> Vec<String> {
    let path = format!("path={}", fixture(fixture_name));
    let result = home.result(&["sym.outline", &path]);
    assert_eq!(result["complete"], true);
    result["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{} {}",
                s["kind"].as_str().unwrap(),
                s["name"].as_str().unwrap()
            )
        })
        .collect()
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_user_file_of_functions_only_leaves_the_functions_of_the_rust_fixture() {
    let home = Home::new("functions");
    home.rules("rust.toml", FUNCTIONS_ONLY);
    assert_eq!(
        outline(&home, "code/symbols.rs"),
        [
            "function area",
            "function new",
            "function norm",
            "function scaled",
            "function total",
            "function main"
        ]
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn without_the_file_the_outline_has_every_kind_of_definition() {
    let home = Home::new("shipped");
    assert_eq!(outline(&home, "code/symbols.rs").len(), 12);
}

#[test]
fn a_user_file_for_awk_and_the_shipped_one_give_the_same_outline() {
    let shipped = Home::new("awk-shipped");
    let expected = ["function square", "function total", "function describe"];
    assert_eq!(outline(&shipped, "code/functions.awk"), expected);

    let user = Home::new("awk-user");
    let text = shipped.run(&["sym.rules", "language=awk"]).stdout;
    let text = serde_json::from_slice::<Value>(&text).unwrap()["rules"]
        .as_str()
        .unwrap()
        .to_owned();
    user.rules("awk.toml", &text);
    assert_eq!(outline(&user, "code/functions.awk"), expected);
}

#[test]
fn sym_rules_is_builtin_without_a_file_and_the_files_path_and_text_with_one() {
    let home = Home::new("rules");
    let builtin = home.result(&["sym.rules", "language=rust"]);
    assert_eq!(builtin["language"], "rust");
    assert_eq!(builtin["source"], "builtin");
    assert!(
        builtin["rules"]
            .as_str()
            .unwrap()
            .contains("[[definition]]")
    );

    let path = home.rules("rust.toml", FUNCTIONS_ONLY);
    let user = home.result(&["sym.rules", "language=rust"]);
    assert_eq!(user["source"], path.to_str().unwrap());
    assert_eq!(user["rules"], FUNCTIONS_ONLY);
}

#[test]
fn sym_rules_for_a_language_without_rules_fails_with_1001() {
    let home = Home::new("no-rules");
    let output = home.run(&["sym.rules", "language=zzz"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["code"], 1001);
    assert_eq!(error["data"]["kind"], "sym.no_rules");
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "a rule file changes the scope tier's symbols, and tree-sitter reads Rust with its grammar"
)]
fn a_broken_user_file_is_reported_with_its_path_and_line_and_the_shipped_rules_stay() {
    let home = Home::new("broken");
    let path = home.rules(
        "rust.toml",
        "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n\n[[definition]]\nscope = \"entity.name.struct\"\nkind = \"widget\"\n",
    );
    let output = home.run(&[
        "sym.outline",
        &format!("path={}", fixture("code/symbols.rs")),
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("{}:7: unknown kind `widget`", path.display())),
        "{stderr}"
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["symbols"].as_array().unwrap().len(), 12);
}

#[test]
fn a_file_for_no_language_is_reported_and_the_session_starts() {
    let home = Home::new("zzz");
    let path = home.rules("zzz.toml", FUNCTIONS_ONLY);
    let output = home.run(&["sym.rules", "language=rust"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("{}: unknown language `zzz`", path.display())),
        "{stderr}"
    );
}

/// Functions only, named.
#[cfg(feature = "tree-sitter")]
const FUNCTION_QUERY: &str = "(function_item name: (identifier) @name) @definition.function\n";

#[cfg(feature = "tree-sitter")]
#[test]
fn a_user_query_of_functions_only_leaves_the_functions_of_the_rust_fixture() {
    let home = Home::new("query-functions");
    let shipped = outline(&home, "code/symbols.rs");
    assert!(shipped.contains(&"class Point".to_owned()), "{shipped:?}");
    home.query("rust", FUNCTION_QUERY);
    let own = outline(&home, "code/symbols.rs");
    assert!(!own.is_empty() && own.len() < shipped.len(), "{own:?}");
    assert!(own.iter().all(|s| s.starts_with("function ")), "{own:?}");
}

#[cfg(feature = "tree-sitter")]
#[test]
fn a_broken_user_query_is_reported_with_its_path_and_the_bundled_one_stays() {
    let home = Home::new("query-broken");
    let shipped = outline(&home, "code/symbols.rs");
    let broken = home.query("rust", "(function_item @definition.function\n");
    let widget = home.query(
        "python",
        "(function_definition name: (identifier) @name) @definition.widget\n",
    );
    let output = home.run(&[
        "sym.outline",
        &format!("path={}", fixture("code/symbols.rs")),
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains(&format!("{}:", broken.display())),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!("{}:", widget.display())) && stderr.contains("widget"),
        "{stderr}"
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["symbols"].as_array().unwrap().len(), shipped.len());
}

#[cfg(feature = "tree-sitter")]
#[test]
fn sym_rules_names_the_query_its_source_and_the_grammar() {
    let home = Home::new("query-rules");
    let result = home.result(&["sym.rules", "language=rust"]);
    assert_eq!(result["query_source"], "builtin");
    assert_eq!(result["grammar"], "tree-sitter-rust 0.24.2");
    let path = home.query("rust", FUNCTION_QUERY);
    let result = home.result(&["sym.rules", "language=rust"]);
    assert_eq!(result["query_source"], path.to_str().unwrap());
    assert_eq!(result["query"], FUNCTION_QUERY);
    let julia = home.result(&["sym.rules", "language=julia"]);
    assert!(
        julia.get("query").is_none() && julia.get("grammar").is_none(),
        "{julia}"
    );
}

#[cfg(not(feature = "tree-sitter"))]
#[test]
fn without_the_feature_a_query_file_is_not_read_and_nothing_is_reported() {
    let home = Home::new("query-default");
    home.query("rust", "(this does not compile");
    let output = home.run(&["sym.rules", "language=rust"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        result.get("query").is_none() && result.get("grammar").is_none(),
        "{result}"
    );
}
