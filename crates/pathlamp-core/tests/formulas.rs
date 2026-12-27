//! Formulas through the commands (markdown 6, formulas-in-the-model):
//! `doc.parse` and `doc.blocks` give them with their TeX and their place, no
//! link is found in one, and search and the outline are as before.

use std::fs;

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A project with `docs/a.md` and `notes.md`, whose text is `notes`; the
/// path of `notes.md`.
fn project(notes: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-formulas-")
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join(".git")).unwrap();
    fs::create_dir_all(base.join("docs")).unwrap();
    fs::write(base.join("docs/a.md"), "# A\n").unwrap();
    fs::write(base.join("notes.md"), notes).unwrap();
    let path = base.join("notes.md").to_string_lossy().into_owned();
    (temp, path)
}

/// The bytes of a span or block in the file.
fn bytes(of: &Value) -> [u64; 2] {
    ["start", "end"].map(|end| of["source"][end]["offset"].as_u64().unwrap())
}

const NOTES: &str = "a $x^2$ b\n\n$$y$$\n\n```math\nz\n```\n\n$5 and $10\n";

#[test]
fn parse_and_blocks_give_the_formulas_and_their_tex() {
    let (_dir, path) = project(NOTES);
    let mut session = Session::new();
    let parsed = call(&mut session, "doc.parse", json!({ "path": path }));
    let given = call(&mut session, "doc.blocks", json!({ "path": path }));
    let blocks = &given["blocks"];
    assert_eq!(&parsed["document"]["blocks"], blocks);

    let span = &blocks[0]["spans"][1];
    assert_eq!(span["kind"], "math", "{span}");
    assert_eq!(span["class"], "math.inline");
    assert_eq!(span["tex"], "x^2");
    assert_eq!(bytes(span), [2, 7]);
    assert_eq!(span["children"][0]["kind"], "text");
    assert_eq!(span["children"][0]["text"], "$x^2$");

    assert_eq!(blocks[1]["kind"], "math", "{}", blocks[1]);
    assert_eq!(blocks[1]["tex"], "y");
    assert!(blocks[1].get("fence").is_none());
    assert_eq!(bytes(&blocks[1]), [11, 16]);

    assert_eq!(blocks[2]["kind"], "math", "{}", blocks[2]);
    assert_eq!(blocks[2]["tex"].as_str().map(str::trim), Some("z"));
    assert_eq!(blocks[2]["fence"], "```");
    assert_eq!(bytes(&blocks[2]), [18, 31]);

    assert_eq!(blocks[3]["kind"], "paragraph");
    let prices = &blocks[3]["spans"];
    assert_eq!(prices.as_array().unwrap().len(), 1, "{prices}");
    assert!(prices[0].get("tex").is_none(), "{prices}");
}

#[test]
fn no_file_name_is_found_in_a_formula() {
    let notes = "$docs/a.md$ and $$docs/a.md$$ and $`docs/a.md`$\n\n\
                 $$docs/a.md$$\n\n$$\ndocs/a.md\n$$\n\n```math\ndocs/a.md\n```\n\n\
                 $5 docs/a.md\n";
    let (_dir, path) = project(notes);
    let found = call(&mut Session::new(), "doc.links", json!({ "path": path }));
    let links = found["links"].as_array().unwrap();
    let at: Vec<_> = links.iter().map(|link| bytes(link)[0]).collect();
    assert_eq!(at, [notes.rfind("docs/a.md").unwrap() as u64], "{links:#?}");
}

#[test]
fn a_heading_with_a_formula_is_in_the_outline_as_it_is_written() {
    let (_dir, path) = project("# The $x_1 + y_1$ of it\n\ncost $5\n\n## $z$\n");
    let outline = call(&mut Session::new(), "doc.outline", json!({ "path": path }));
    let headings = outline["headings"].as_array().unwrap();
    let of = |key: &str| -> Vec<String> {
        let text = |heading: &Value| heading[key].as_str().unwrap().to_string();
        headings.iter().map(text).collect()
    };
    assert_eq!(of("text"), ["The $x_1 + y_1$ of it", "$z$"]);
    assert_eq!(of("slug"), ["the-x_1--y_1-of-it", "z"]);
}

#[test]
fn search_finds_what_is_written_in_a_formula() {
    let text = "a $x_1$ b\n\n$$\ny_1\n$$\n\n```math\nz_1\n```\n";
    let (_dir, path) = project(text);
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({ "path": path }));
    let params = json!({ "pattern": "[xyz]_1", "mode": "regex" });
    call(&mut session, "search.start", params);
    let found = call(&mut session, "search.matches", json!({}));
    let matches = found["matches"].as_array().unwrap();
    let start = |m: &Value| m["range"]["start"]["offset"].as_u64().unwrap() as usize;
    let starts: Vec<_> = matches.iter().map(start).collect();
    let expected = ["x_1", "y_1", "z_1"].map(|tex| text.find(tex).unwrap());
    assert_eq!(starts, expected);
}
