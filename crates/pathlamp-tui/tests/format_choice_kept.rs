//! The choice made with `=` is kept for each file of data while the viewer
//! runs (markdown 6, format-choice-kept; P122): after the help, after
//! another document and after the file was closed, a JSON, a JSON Lines and
//! an XML file is shown as it was left, on its place, in the first frame,
//! whatever `format.auto` says. `written_kept.rs` has the same for
//! markdown; what a job makes is in `format_choice_kept_job.rs`, and what
//! cannot be shown formatted in `format_choice_kept_invalid.rs`.
//!
//! The place is the one a viewer that nobody chose in is shown on after the
//! same steps, when `format.auto` shows the file that way by itself.

mod choice_common;
mod written_common;

use choice_common::*;
use pathlamp_tui::{Event, Size};
use serde_json::json;
use written_common::Viewer;

const RECORDS: usize = 120;

/// Each choice with the values of `format.auto` that say the opposite for
/// these files, and the one that says the same.
const AGAINST: [(bool, &str, &str); 3] = [
    (true, "never", "always"),
    (true, "minified", "always"),
    (false, "always", "never"),
];

/// A viewer in which the reader chose `enabled` against `auto`.
fn chosen(data: Data, enabled: bool, auto: &str) -> Viewer {
    let mut v = viewer_on(data, &data.text(RECORDS), auto);
    assert_eq!(v.format(), data.shown(!enabled), "{data:?} at {auto}");
    assert_eq!(choose(&mut v, enabled), data.shown(enabled));
    v
}

/// To a row of record 28 or so, not the first on the screen.
fn go_down(v: &mut Viewer) {
    v.go_to(30);
    v.ok("view.scroll", json!({"unit": "line", "count": -4}));
}

/// Every way back, for `data`: the frame of the turn that shows the file
/// again, before any other, and the one when the jobs of it have ended.
fn is_shown_as_it_was_left(data: Data) {
    for (enabled, auto, same) in AGAINST {
        for way in ways() {
            let what = format!("{data:?}, {enabled} at {auto}: {}", way.name);
            let mut v = chosen(data, enabled, auto);
            let mut expected = viewer_on(data, &data.text(RECORDS), same);
            for v in [&mut v, &mut expected] {
                go_down(v);
                walk(v, &data.name(), &way.steps);
            }
            assert_eq!(seen(&mut v), seen(&mut expected), "{what}");
            assert_eq!(v.format(), data.shown(enabled), "{what}");
            assert_eq!(v.current(), data.name(), "{what}");
            v.settle();
            expected.settle();
            assert_eq!(seen(&mut v), seen(&mut expected), "{what}, settled");
        }
    }
}

#[test]
fn a_json_file_is_shown_as_it_was_left_whatever_was_shown_between() {
    is_shown_as_it_was_left(Data::Json);
}

#[test]
fn a_json_lines_file_is_shown_as_it_was_left_whatever_was_shown_between() {
    is_shown_as_it_was_left(Data::JsonLines);
}

#[test]
fn an_xml_file_is_shown_as_it_was_left_whatever_was_shown_between() {
    is_shown_as_it_was_left(Data::Xml);
}

/// The screen left is the screen come back to: the cursor's source line,
/// its row and the top.
#[test]
fn the_way_back_leads_to_the_screen_that_was_left() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            for way in ways().iter().filter(|way| way.is_back()) {
                let what = format!("{data:?}, {enabled} at {auto}: {}", way.name);
                let mut v = chosen(data, enabled, auto);
                go_down(&mut v);
                let before = (seen(&mut v), v.place());
                walk(&mut v, &data.name(), &way.steps);
                assert_eq!(seen(&mut v), before.0, "{what}");
                assert_eq!(v.place(), before.1, "{what}");
            }
        }
    }
}

/// By the keys, as a reader does it, and seen after the one turn of the
/// key that closes the help: the other view is never drawn between.
#[test]
fn the_help_by_its_key_and_back() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = viewer_on(data, &data.text(RECORDS), auto);
            v.press(&["="]);
            assert_shown(&mut v, data, enabled, 1, "after =");
            let before = v.frame();
            v.press(&["f1"]);
            assert_eq!(v.ok("doc.info", json!({}))["kind"], "help");
            let q = pathlamp_keymap::parse("q").unwrap();
            v.view.sender().send(Event::Key(q)).unwrap();
            v.view.turn().unwrap();
            assert_eq!(v.frame(), before, "{data:?}, {enabled} at {auto}");
            assert_shown(&mut v, data, enabled, 1, "after the help");
        }
    }
}

/// The status line says it as well, and has no message.
#[test]
fn the_status_line_says_formatted_again() {
    for data in KINDS {
        let mut v = chosen(data, true, "never");
        let other = v.path("other.md");
        v.ok("doc.open", json!({"path": other}));
        assert!(!v.status().contains("formatted"), "{}", v.status());
        v.ok("nav.back", json!({}));
        let status = v.status();
        assert!(status.contains("formatted"), "{data:?}: {status}");
        assert!(!status.contains("not formatted"), "{data:?}: {status}");
    }
}

/// `=` again changes what is kept.
#[test]
fn the_last_choice_is_the_one_kept() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = chosen(data, enabled, auto);
            for enabled in [!enabled, enabled] {
                v.ok("view.format", json!({}));
                walk(&mut v, &data.name(), &ways()[1].steps);
                assert_shown(&mut v, data, enabled, 1, auto);
            }
        }
    }
}

/// Each file has its own choice, and one that nobody chose for follows
/// `format.auto`.
#[test]
fn two_files_have_a_choice_each() {
    for auto in ["never", "always"] {
        let mut v = viewer_on(Data::Json, &Data::Json.text(RECORDS), auto);
        v.write_file("doc.xml", &Data::Xml.text(RECORDS));
        v.write_file("doc.jsonl", &Data::JsonLines.text(RECORDS));
        let shown = |v: &mut Viewer, data: Data, enabled: bool| {
            let path = v.path(&data.name());
            v.ok("doc.open", json!({"path": path}));
            assert_shown(v, data, enabled, 1, &format!("{data:?} at {auto}"));
        };
        choose(&mut v, true);
        shown(&mut v, Data::Xml, auto == "always");
        choose(&mut v, false);
        for _ in 0..2 {
            shown(&mut v, Data::Json, true);
            shown(&mut v, Data::JsonLines, auto == "always");
            shown(&mut v, Data::Xml, false);
        }
        // Changed for the one, it is not for the other.
        shown(&mut v, Data::Json, true);
        choose(&mut v, false);
        shown(&mut v, Data::Xml, false);
        choose(&mut v, true);
        shown(&mut v, Data::Json, false);
        shown(&mut v, Data::Xml, true);
    }
}

/// A markdown file and a file of data are remembered side by side.
#[test]
fn markdown_and_data_have_a_choice_each() {
    let mut v = chosen(Data::Json, true, "never");
    let (doc, other) = (v.path("doc.json"), v.path("other.md"));
    v.ok("doc.open", json!({"path": other}));
    assert_eq!(v.format(), written_common::as_rendered());
    v.write_out();
    v.ok("doc.open", json!({"path": doc}));
    assert_shown(&mut v, Data::Json, true, 1, "back from markdown");
    v.ok("doc.open", json!({"path": other}));
    v.assert_written("body of **other**");
}

/// The history has places, not choices: a place left before `=` is shown
/// as the file was left last.
#[test]
fn back_does_not_bring_an_older_choice() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = viewer_on(data, &data.text(RECORDS), auto);
            let (doc, other) = (v.path(&data.name()), v.path("other.md"));
            v.ok("nav.goto", json!({"path": doc, "line": 60}));
            choose(&mut v, enabled);
            v.ok("doc.open", json!({"path": other}));
            // Over the place it was shown the other way at.
            v.ok("nav.back", json!({"count": 2}));
            assert_shown(&mut v, data, enabled, 1, auto);
            choose(&mut v, !enabled);
            v.ok("nav.forward", json!({"count": 2}));
            v.ok("nav.back", json!({}));
            assert_eq!(v.format(), data.shown(!enabled), "{data:?} at {auto}");
        }
    }
}

/// The panes show a file too: the history's entries and the directory's.
#[test]
fn a_file_picked_in_a_pane_is_shown_as_it_was_left() {
    for (enabled, auto, _) in AGAINST {
        let data = Data::Json;
        let mut v = chosen(data, enabled, auto);
        let other = v.path("other.md");
        v.ok("doc.open", json!({"path": other}));
        v.ok("pane.open", json!({"name": "history", "focus": true}));
        v.ok("pane.move", json!({"index": 0}));
        v.ok("pane.pick", json!({}));
        assert_eq!(v.current(), "doc.json");
        assert_eq!(v.format(), data.shown(enabled), "history, {auto}");
        v.ok("pane.close", json!({"name": "history"}));

        v.ok("doc.open", json!({"path": other}));
        v.ok("pane.open", json!({"name": "dir", "focus": true}));
        v.ok(
            "pane.find",
            json!({"name": "dir", "text": "doc.json", "direction": "next"}),
        );
        v.ok("pane.pick", json!({"name": "dir"}));
        assert_eq!(v.current(), "doc.json");
        assert_eq!(v.format(), data.shown(enabled), "directory, {auto}");
    }
}

/// Opened from a list at a line: the choice stands and the line is shown.
#[test]
fn a_hit_followed_from_a_list_shows_the_file_as_it_was_left() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = chosen(data, enabled, auto);
            v.ok("search.filter_lines", json!({"pattern": "item 77"}));
            // The first row is of the list itself.
            v.ok("view.scroll", json!({"unit": "line"}));
            v.ok("view.follow", json!({}));
            assert_eq!(v.current(), data.name());
            assert_shown(&mut v, data, enabled, 77, auto);
        }
    }
}

/// The file was written to while another was shown, or while it was
/// closed: it is the same file.
#[test]
fn a_file_changed_behind_the_reader_is_shown_as_it_was_left() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            for close in [false, true] {
                let what = format!("{data:?} at {auto}, closed: {close}");
                let mut v = chosen(data, enabled, auto);
                let (doc, other) = (v.path(&data.name()), v.path("other.md"));
                v.ok("doc.open", json!({"path": other}));
                if close {
                    v.ok("doc.close", json!({"path": doc}));
                }
                let text = data.text(RECORDS).replace("item 1", "item 7001");
                v.write_file(&data.name(), &text);
                if !close {
                    v.ok("doc.reload", json!({"path": doc}));
                }
                v.ok("doc.open", json!({"path": doc}));
                assert_eq!(v.format(), data.shown(enabled), "{what}");
                assert!(v.shows("item 7001"), "{what}: {:#?}", v.body());
            }
        }
    }
}

/// And a reload after the way back does not end it.
#[test]
fn a_reload_after_the_way_back_keeps_the_choice() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = chosen(data, enabled, auto);
            walk(&mut v, &data.name(), &ways()[1].steps);
            v.write_file(&data.name(), &data.text(RECORDS + 1));
            v.ok("doc.reload", json!({}));
            assert_shown(&mut v, data, enabled, 1, auto);
        }
    }
}

/// Another size: what is kept is the choice.
#[test]
fn it_is_kept_over_a_resize_while_another_file_is_shown() {
    for (enabled, auto, same) in AGAINST {
        let data = Data::Json;
        let mut v = chosen(data, enabled, auto);
        let size = Size {
            width: 40,
            height: 12,
        };
        let (doc, other) = (v.path("doc.json"), v.path("other.md"));
        v.ok("doc.open", json!({"path": other}));
        v.ok("view.resize", json!({"width": 40, "height": 12}));
        v.ok("doc.open", json!({"path": doc}));
        v.ok("view.goto", json!({"target": "top"}));
        let options = [("format.auto", json!(same))];
        let mut expected = viewer_of(data, &data.text(RECORDS), size, &options);
        assert_eq!(v.body(), expected.body(), "{enabled} at {auto}");
    }
}

/// Away and back in one request the view catches up with once.
#[test]
fn it_is_kept_when_the_view_never_showed_the_other_file() {
    for data in KINDS {
        for (enabled, auto, _) in AGAINST {
            let mut v = chosen(data, enabled, auto);
            let (doc, other) = (v.path(&data.name()), v.path("other.md"));
            v.batch(&[
                ("doc.open", json!({"path": other})),
                ("doc.close", json!({"path": doc})),
                ("doc.open", json!({"path": doc})),
            ]);
            assert_shown(&mut v, data, enabled, 1, auto);
            // Chosen, left, closed and opened in one request.
            v.batch(&[
                ("view.format", json!({"enabled": !enabled})),
                ("doc.open", json!({"path": other})),
                ("doc.close", json!({"path": doc})),
                ("doc.open", json!({"path": doc})),
                ("view.format", json!({"enabled": enabled})),
                ("doc.open", json!({"path": other})),
                ("doc.open", json!({"path": doc})),
            ]);
            assert_shown(&mut v, data, enabled, 1, auto);
        }
    }
}

/// The session makes the names of a link and of the file it leads to one
/// document, so it has one choice.
#[cfg(unix)]
#[test]
fn a_file_opened_by_another_name_of_it_is_shown_as_it_was_left() {
    for (enabled, auto, _) in AGAINST {
        let mut v = chosen(Data::Json, enabled, auto);
        std::os::unix::fs::symlink(v.path("doc.json"), v.path("name.json")).unwrap();
        for path in [v.path("other.md"), v.path("name.json")] {
            v.ok("doc.open", json!({"path": path}));
        }
        assert_eq!(v.current(), "doc.json");
        assert_shown(&mut v, Data::Json, enabled, 1, auto);
    }
}

/// `format.auto` is for files without a choice: changed after the way
/// back, or while another file is shown, it changes nothing here.
#[test]
fn a_change_of_the_option_leaves_a_file_with_a_choice() {
    for data in KINDS {
        for enabled in [true, false] {
            for away in [true, false] {
                let what = format!("{data:?}, {enabled}, changed away: {away}");
                let auto = if enabled { "never" } else { "always" };
                let mut v = chosen(data, enabled, auto);
                let (doc, other) = (v.path(&data.name()), v.path("other.md"));
                for auto in ["always", "minified", "never", "always"] {
                    v.ok("doc.open", json!({"path": other}));
                    if away {
                        v.set("format.auto", auto);
                    }
                    v.ok("doc.open", json!({"path": doc}));
                    if !away {
                        v.set("format.auto", auto);
                    }
                    assert_shown(&mut v, data, enabled, 1, &format!("{what}, {auto}"));
                }
            }
        }
    }
}

/// Chosen as it was shown already: that is a choice too, and holds when
/// `format.auto` changes.
#[test]
fn a_choice_that_changed_nothing_is_kept() {
    for data in KINDS {
        for (enabled, auto, changed) in [(true, "always", "never"), (false, "never", "always")] {
            let mut v = viewer_on(data, &data.text(RECORDS), auto);
            assert_eq!(choose(&mut v, enabled), data.shown(enabled));
            let (doc, other) = (v.path(&data.name()), v.path("other.md"));
            v.ok("doc.open", json!({"path": other}));
            v.ok("doc.open", json!({"path": doc}));
            v.set("format.auto", changed);
            assert_shown(&mut v, data, enabled, 1, changed);
            v.ok("doc.open", json!({"path": other}));
            v.ok("doc.open", json!({"path": doc}));
            assert_shown(&mut v, data, enabled, 1, changed);
        }
    }
}
