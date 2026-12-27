//! Standard input by a path that is none of the system's names for it, in
//! a session that streams: it is `-` all the same, with one reader (story
//! process-substitution-opens).
#![cfg(target_os = "linux")]

mod common;
mod typed_pipes_common;

use serde_json::json;
use typed_pipes_common::*;

#[test]
fn a_path_that_leads_to_the_pipe_of_standard_input_is_dash() {
    for first in ["-", "own", "//dev/stdin"] {
        let place = Place::new();
        // The shell's process becomes the server's.
        let mut server = Server::start_after(&place, "ln -s /proc/$$/fd/0 own; ");
        assert_eq!(server.open(first)["path"], "-", "{first}");
        for name in ["own", "//dev/stdin", "/dev/stdin", "-"] {
            assert_eq!(server.open(name)["path"], "-", "{first}, {name}");
            let location = server.result("nav.goto", json!({ "path": name }));
            assert_eq!(location["path"], "-", "{first}, {name}");
        }
        assert_eq!(server.open_paths(), ["-"], "{first}");
        let lines: Vec<String> = (0..50).map(|n| format!("line {n}\n")).collect();
        for line in &lines {
            server.write_stdin(line);
        }
        server.shows("-", &lines.concat());
    }
}

/// The file or the pipe `./-` has no part in what `-` is, also when it is
/// the one that is open.
#[test]
fn dash_is_opened_beside_an_open_file_or_pipe_of_that_name() {
    for piped in [false, true] {
        let place = Place::new();
        let mut held = None;
        if piped {
            held = Some(place.feed("-").1);
        } else {
            place.write("-", "a file\n");
        }
        let mut server = Server::start(&place);
        server.write_stdin("the input\n");
        for method in ["doc.open", "nav.goto"] {
            assert_eq!(server.open("./-")["path"], place.path("-"));
            let opened = server.result(method, json!({"path": "-"}));
            assert_eq!(opened["path"], "-", "piped {piped}, {method}: {opened}");
            server.shows("-", "the input\n");
            server.result("doc.close", json!({"path": "-"}));
        }
        drop(held);
    }
}
