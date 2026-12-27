//! `doc.draw` of a formula and of a diagram by `pathlamp run --wait`
//! (markdown 6, formula-svg), as a black box: a script gets an SVG, or the
//! reason why not, without a terminal.

mod common;
#[cfg(feature = "pictures")]
#[path = "../../../test-support/svg.rs"]
mod svg;

use std::process::Stdio;

use serde_json::{Value, json};

const TEXT: &str = "\
$$
\\frac{a+b}{c}
$$

$$
\\nosuchcommand
$$

```mermaid
flowchart TD
    a[Alpha] --> b[Beta]
```
";

/// The result of `doc.draw` for each block of [`TEXT`].
fn results() -> [Value; 3] {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.md"), TEXT).unwrap();
    ["b1", "b2", "b3"].map(|block| {
        let output = common::pathlamp()
            .args(["run", "--wait", "doc.draw", "path=a.md"])
            .arg(format!("block={block}"))
            .current_dir(dir.path())
            .env_remove("PATHLAMP")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{block}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    })
}

#[cfg(feature = "pictures")]
#[test]
fn a_script_gets_the_svg_of_a_formula() {
    let results = results();
    let em = |name: &str| results[0][name].as_f64().unwrap_or(f64::NAN);
    let text = results[0]["svg"].as_str().unwrap_or_default();
    let drawn = svg::formula(text, em("width"), em("height"), em("depth"));
    let drawn = drawn.unwrap_or_else(|wrong| panic!("{wrong}: {results:?}"));
    assert_eq!(drawn.shapes.len(), 5);
    assert_eq!(results[1], json!({"block": "b2", "reason": "invalid"}));
    assert_eq!(results[2]["width"], 9, "{results:?}");
}

#[cfg(not(feature = "pictures"))]
#[test]
fn without_the_feature_a_script_is_told_so() {
    let results = results();
    for (result, block) in results.iter().zip(["b1", "b2"]) {
        assert_eq!(*result, json!({"block": block, "reason": "unsupported"}));
    }
    assert_eq!(results[2]["width"], 9, "{results:?}");
}
