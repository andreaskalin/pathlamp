//! `fs.classify` of a path that leads to a named pipe, a socket or a
//! device says which it is, whatever the name's extension, and does not
//! open it. Story project-files-looked-at-first.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::Path;

use project_files_common::{Behind, Project};
use serde_json::json;

/// The names of a file of every sort: a known extension, an unknown one,
/// none, and an image's.
const NAMES: [&str; 5] = ["x.md", "x.rs", "x.unknownext", "x", "x.png"];

#[track_caller]
fn classify_says(project: &Project, path: &Path, what: &str) {
    let (answers, _) = project.batch(&[("fs.classify", json!({ "path": path }))]);
    project.assert_no_pipe_was_opened();
    let error = &answers[0]["error"];
    assert_eq!(error["code"], 1003, "{}", answers[0]);
    assert_eq!(error["data"]["kind"], "fs.unreadable", "{}", answers[0]);
    assert_eq!(
        error["message"],
        format!("cannot classify `{}`: is a {what}", path.display())
    );
}

#[test]
fn classify_says_that_a_path_leads_to_a_named_pipe() {
    for name in NAMES {
        for behind in [Behind::Pipe, Behind::LinkToPipe] {
            let mut project = Project::new();
            let path = project.put(&format!("project/{name}"), behind);
            classify_says(&project, &path, "named pipe");
        }
    }
}

#[test]
fn classify_says_that_a_path_leads_to_a_socket() {
    for name in NAMES {
        let project = Project::new();
        let socket = project.beside("s");
        let _bound = UnixListener::bind(&socket).unwrap();
        let link = project.root.join(name);
        symlink(&socket, &link).unwrap();
        classify_says(&project, &socket, "socket");
        classify_says(&project, &link, "socket");
    }
}

#[test]
fn classify_says_that_a_path_leads_to_a_device() {
    for name in NAMES {
        let project = Project::new();
        let link = project.root.join(name);
        symlink("/dev/null", &link).unwrap();
        classify_says(&project, &link, "device");
    }
    classify_says(&Project::new(), Path::new("/dev/null"), "device");
    classify_says(&Project::new(), Path::new("/dev/tty"), "device");
}

#[test]
fn guard_classify_of_a_missing_file_with_a_known_extension_and_of_a_link() {
    let project = Project::new();
    project.write("project/real", "text\n");
    symlink("real", project.root.join("way")).unwrap();
    let path = |name: &str| json!({"path": project.root.join(name)});
    let (answers, _) = project.batch(&[
        ("fs.classify", path("gone.md")),
        ("fs.classify", path("way")),
        ("fs.classify", path("gone")),
    ]);
    assert_eq!(answers[0]["result"]["document_kind"], "markdown");
    assert_eq!(answers[1]["result"]["document_kind"], "text");
    assert_eq!(answers[2]["error"]["code"], 1001);
}
