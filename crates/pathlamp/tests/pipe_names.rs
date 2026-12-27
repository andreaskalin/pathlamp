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
