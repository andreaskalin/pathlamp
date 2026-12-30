//! A hit opens its file, whatever the file is called: names that a link
//! target reads something into (`#`, `%XX`, `:LINE`), each with a file
//! of the shortened name beside it.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A project (with `.git`) removed on drop.
struct Project {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-hit-")
            .tempdir()
            .unwrap();
        fs::create_dir_all(temp.path().join(".git")).unwrap();
        Project {
            root: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        }
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.root.join(file).to_string_lossy().into_owned()
    }
}

#[test]
fn a_markdown_link_with_an_escaped_hash_sign_goes_to_the_heading() {
    let project = Project::new();
    project.write("index.md", "[go](c%23/a.md#my%2Dpart)\n");
    project.write("c#/a.md", "# A\n\ntext\n\n## My part\n");
    project.write("c", "shortened\n");
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": project.path("index.md")}));

    let links = call(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(links["links"][0]["broken"], false, "{links}");
    let followed = call(&mut session, "nav.follow", json!({"link": links["links"][0]["id"]}));

    assert_eq!(followed["location"]["path"], project.path("c#/a.md"));
    assert_eq!(followed["location"]["pos"]["line"], 5);
}
