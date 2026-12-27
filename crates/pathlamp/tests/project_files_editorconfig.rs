//! An `.editorconfig` that is no ordinary file of a sensible size, beside
//! the file opened, above it or above the project, is not read: the file
//! opens at once, the other `.editorconfig` files hold, and one message
//! names the file that was left out. Story project-files-looked-at-first.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use project_files_common::{Behind, LIMIT, Project};
use serde_json::json;

/// The three `.editorconfig` files above `project/sub/b.rs`, the nearest
/// first, and the tab width each gives.
const FILES: [(&str, usize); 3] = [
    ("project/sub/.editorconfig", 7),
    ("project/.editorconfig", 5),
    (".editorconfig", 3),
];

/// The tab width when no `.editorconfig` gives one.
const DEFAULT_WIDTH: usize = 4;

fn settings(width: usize) -> String {
    format!("[*]\ntab_width = {width}\n")
}

fn project() -> Project {
    let project = Project::new();
    for (name, width) in FILES {
        project.write(name, &settings(width));
    }
    project.write("project/sub/b.rs", "\tx\n");
    project.write("project/sub/c.rs", "\tx\n");
    project
}

/// The width of the tab in `project/sub/b.rs` when the files `left_out`
/// give nothing.
fn width_without(left_out: &[&str]) -> usize {
    FILES
        .iter()
        .find(|(name, _)| !left_out.contains(name))
        .map_or(DEFAULT_WIDTH, |(_, width)| *width)
}

/// The width of the tab `pathlamp render` writes, and how it ended.
#[track_caller]
fn rendered(project: &Project) -> (usize, project_files_common::Ended) {
    let ended = project.pathlamp(&["render", "sub/b.rs"], "");
    assert_eq!(ended.code, Some(0), "stderr: {}", ended.stderr);
    let width = ended.stdout.find('x').unwrap();
    (width, ended)
}

/// `behind` in the place of the nearest file, then of the nearest two,
/// then of all, is left out each time, named, and the rest hold.
#[track_caller]
fn left_out_wherever_it_is(behind: Behind) {
    for count in 1..=FILES.len() {
        let mut project = project();
        let names: Vec<&str> = FILES[..count].iter().map(|(name, _)| *name).collect();
        let paths: Vec<PathBuf> = names.iter().map(|n| project.put(n, behind)).collect();
        let (width, ended) = rendered(&project);
        assert_eq!(width, width_without(&names), "{names:?}");
        project.assert_no_pipe_was_opened();
        for path in &paths {
            ended.assert_names_once(path);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_link_to_dev_zero_is_left_out() {
    left_out_wherever_it_is(Behind::Zero);
}

#[test]
fn a_link_to_the_terminal_is_left_out() {
    left_out_wherever_it_is(Behind::Terminal);
}

#[test]
fn a_pipe_is_left_out() {
    left_out_wherever_it_is(Behind::Pipe);
}

#[test]
fn a_link_to_a_pipe_is_left_out() {
    left_out_wherever_it_is(Behind::LinkToPipe);
}

#[test]
fn a_file_of_100_mb_is_left_out() {
    left_out_wherever_it_is(Behind::Huge);
}

/// The commands that read one file, each in a session of its own.
#[test]
fn every_command_that_reads_a_file_answers() {
    let requests = [
        "doc.open",
        "doc.parse",
        "doc.text",
        "doc.outline",
        "doc.links",
        "sym.outline",
    ];
    for method in requests {
        let mut project = project();
        let path = project.put(FILES[0].0, Behind::Pipe);
        let file = project.up.join("project/sub/b.rs");
        let (answers, ended) = project.batch(&[(method, json!({ "path": file }))]);
        assert!(answers[0]["result"].is_object(), "{method}: {}", answers[0]);
        project.assert_no_pipe_was_opened();
        ended.assert_names_once(&path);
    }
}

#[test]
fn the_message_comes_once_in_a_session_and_not_for_each_file_opened() {
    let mut project = project();
    let near = project.put(FILES[0].0, Behind::Pipe);
    let far = project.put(FILES[2].0, Behind::Huge);
    let open = |name: &str| ("doc.open", json!({"path": project.up.join(name)}));
    let (answers, ended) = project.batch(&[
        open("project/sub/b.rs"),
        open("project/sub/c.rs"),
        ("doc.reload", json!({})),
        open("project/sub/b.rs"),
    ]);
    for answer in &answers {
        assert!(answer["error"].is_null(), "{answer}");
    }
    project.assert_no_pipe_was_opened();
    ended.assert_names_once(&near);
    ended.assert_names_once(&far);
}

/// `behind` beside the file the viewer opens: the text is on the screen,
/// the last row names the file left out, and the keys still work.
#[track_caller]
fn the_viewer_opens_beside(behind: Behind) {
    let mut project = project();
    project.put(FILES[0].0, behind);
    let viewer = project.viewer("project/sub/b.rs");
    let shown = viewer.wait_for(
        |screen| {
            // The width that the next file up gives.
            screen.contains("     x")
                && screen
                    .rows()
                    .last()
                    .is_some_and(|row| row.contains(".editorconfig"))
        },
        LIMIT,
    );
    assert!(shown.is_ok(), "{:#?}", viewer.screen().rows());
    viewer.send_keys("q").unwrap();
    assert_eq!(viewer.wait_exit(LIMIT).unwrap().exit_code(), 0);
    project.assert_no_pipe_was_opened();
}

#[test]
fn the_viewer_leaves_a_link_to_its_terminal_out_and_says_so() {
    the_viewer_opens_beside(Behind::Terminal);
}

#[test]
fn the_viewer_leaves_a_pipe_out_and_says_so() {
    the_viewer_opens_beside(Behind::Pipe);
}

#[test]
fn the_viewer_leaves_a_file_of_100_mb_out_and_says_so() {
    the_viewer_opens_beside(Behind::Huge);
}

/// `text` made `size` bytes long by comments before it.
fn padded(text: &str, size: usize) -> String {
    let mut all = "#\n".repeat((size - text.len()) / 2);
    if all.len() + text.len() < size {
        all.insert(0, '#');
    }
    all.push_str(text);
    assert_eq!(all.len(), size);
    all
}

#[test]
fn a_file_just_over_128_kib_is_left_out_whole() {
    let project = project();
    // The setting comes first: it does not hold either.
    let text = settings(7) + &padded("", (128 << 10) + 1 - settings(7).len());
    project.write(FILES[0].0, &text);
    let (width, ended) = rendered(&project);
    assert_eq!(width, 5);
    ended.assert_names_once(&project.up.join(FILES[0].0));
}

// What stays as it is.

#[test]
fn guard_a_file_of_128_kib_is_read_to_its_end() {
    let project = project();
    project.write(FILES[0].0, &padded(&settings(7), 128 << 10));
    let (width, ended) = rendered(&project);
    assert_eq!((width, ended.stderr.as_str()), (7, ""));
}

#[test]
fn guard_a_link_to_an_ordinary_file_is_read() {
    let project = project();
    let near = project.up.join(FILES[0].0);
    fs::remove_file(&near).unwrap();
    fs::write(project.beside("shared"), settings(7)).unwrap();
    symlink(project.beside("shared"), &near).unwrap();
    let (width, ended) = rendered(&project);
    assert_eq!((width, ended.stderr.as_str()), (7, ""));

    fs::remove_file(&near).unwrap();
    symlink("../../.editorconfig", &near).unwrap();
    let (width, ended) = rendered(&project);
    assert_eq!((width, ended.stderr.as_str()), (3, ""));
}

#[test]
fn guard_a_directory_a_dangling_link_and_a_loop_are_as_no_file() {
    for &behind in Behind::NOTHING {
        for count in 1..=FILES.len() {
            let mut project = project();
            let names: Vec<&str> = FILES[..count].iter().map(|(name, _)| *name).collect();
            for name in &names {
                project.put(name, behind);
            }
            let (width, _) = rendered(&project);
            assert_eq!(width, width_without(&names), "{behind:?} {names:?}");
        }
    }
}
