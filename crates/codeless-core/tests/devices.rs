//! What `doc.open` and `doc.parse` refuse to read: a device that has no
//! end. A FIFO is read as a file is.
//!
//! The tests use `/dev/null`, which is a character device like
//! `/dev/zero` and `/dev/urandom` but ends at once, so a build that does
//! not refuse devices fails them instead of reading until memory runs out.

use std::io::Write;
use std::path::Path;
use std::process::Command;

use codeless_core::Session;
use serde_json::json;

fn refused(method: &str, path: &str) {
    let mut session = Session::new();
    let error = session
        .dispatch(method, json!({ "path": path }))
        .unwrap_err();
    assert_eq!(error.code(), 1003, "{method} {path}");
    assert_eq!(error.kind(), "doc.unreadable", "{method} {path}");
    assert!(error.to_string().contains("is a device"), "{error}");
}

#[test]
fn a_character_device_is_refused_by_open_and_parse() {
    for device in ["/dev/null"] {
        if !Path::new(device).exists() {
            continue;
        }
        refused("doc.open", device);
        refused("doc.parse", device);
    }
}

#[test]
#[cfg(unix)]
fn a_symlink_to_a_device_is_refused_too() {
    if !Path::new("/dev/null").exists() {
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("codeless-devices-link-")
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    std::fs::create_dir_all(&dir).unwrap();
    let link = dir.join("null");
    let _ = std::fs::remove_file(&link);
    if std::os::unix::fs::symlink("/dev/null", &link).is_err() {
        return;
    }
    refused("doc.parse", link.to_str().unwrap());
}

#[test]
fn a_fifo_is_read_as_a_file_is() {
    let temp = tempfile::Builder::new()
        .prefix("codeless-devices-fifo-")
        .tempdir()
        .unwrap();
    let dir = temp.path().to_owned();
    std::fs::create_dir_all(&dir).unwrap();
    let fifo = dir.join("pipe");
    let _ = std::fs::remove_file(&fifo);
    let made = Command::new("mkfifo").arg(&fifo).status();
    if !made.is_ok_and(|status| status.success()) {
        return;
    }
    let writer = {
        let fifo = fifo.clone();
        std::thread::spawn(move || {
            let mut file = std::fs::OpenOptions::new().write(true).open(fifo).unwrap();
            file.write_all(b"# From a fifo\n").unwrap();
        })
    };
    let mut session = Session::new();
    let document = session
        .dispatch("doc.parse", json!({ "path": fifo }))
        .unwrap();
    writer.join().unwrap();
    assert_eq!(document["document"]["kind"], "markdown");
}
