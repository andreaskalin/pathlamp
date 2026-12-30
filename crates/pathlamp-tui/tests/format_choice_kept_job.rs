//! The choice kept for a file of data (markdown 6, format-choice-kept;
//! P122) whose plan a job makes: when one comes back to it the file is
//! formatted without another `=`, by the plan that was made, or by the job
//! that runs, or, when the file was closed and its plan with it, by one
//! new job.
//!
//! The job waits at a gate, and is counted by `job.list`.

mod choice_common;
mod written_common;

use choice_common::*;
use pathlamp_term::ColorDepth;
use serde_json::json;
use written_common::{SIZE, Viewer, read_whole, viewer_in};

/// Enough for over [`JOB_BYTES`] in either kind.
const RECORDS: usize = 9000;

/// JSON Lines need no job, whatever their size.
const LARGE: [Data; 2] = [Data::Json, Data::Xml];

/// The values of `format.auto` that show these files as written.
const OFF: [&str; 2] = ["never", "minified"];

/// A viewer on a large file, opened with the gate closed: `minified` has
/// the plan made to know how the lines split, `never` has not. Without
/// colours, which would take most of the time.
fn viewer(data: Data, auto: &str) -> (Viewer, Gate) {
    let text = data.text(RECORDS);
    assert!(text.len() > JOB_BYTES, "{}", text.len());
    let files = [("other.md", "# Other\n\nitem 1\n"), (&*data.name(), &*text)];
    let options = [("format.auto", json!(auto))];
    let mut v = viewer_in(ColorDepth::None, &files, SIZE, &options);
    let gate = Gate::of(&mut v);
    gate.close();
    let doc = v.path(&data.name());
    v.ok("doc.open", json!({"path": doc}));
    read_whole(&mut v.view);
    (v, gate)
}

/// Some of the ways, for files this large: one that leads back and one
/// that opens again, of those that close the file and of the others.
fn few(closes: bool) -> Vec<Way> {
    let names = [
        "the help",
        "another document, opened again",
        "closed, and opened again",
        "closed, and back",
    ];
    let mut few = ways();
    few.retain(|way| way.closes == closes && names.contains(&way.name));
    assert_eq!(few.len(), 2);
    few
}

/// The states of the jobs that made or make a plan.
fn states(v: &mut Viewer) -> Vec<String> {
    let jobs = plan_jobs(v).into_iter();
    jobs.map(|(_, state)| state).collect()
}

/// To a record far down, the cursor off the first row of the screen.
fn go_down(v: &mut Viewer) {
    v.go_to(5000);
    v.ok("view.scroll", json!({"unit": "line", "count": -4}));
}

/// The file formatted by the reader, its job ended.
fn formatted(data: Data, auto: &str) -> (Viewer, Gate) {
    let (mut v, gate) = viewer(data, auto);
    assert_eq!(choose(&mut v, true)["reason"], "pending");
    gate.open();
    v.settle();
    assert_eq!(v.format(), data.formatted());
    assert_eq!(states(&mut v), ["done"]);
    (v, gate)
}

/// The plan is there: formatted in the first frame, on the place left.
#[test]
fn a_file_whose_job_ended_is_formatted_in_the_first_frame_without_another() {
    for data in LARGE {
        for auto in OFF {
            for way in few(false) {
                let what = format!("{data:?} at {auto}: {}", way.name);
                let (mut v, _gate) = formatted(data, auto);
                go_down(&mut v);
                let before = seen(&mut v);
                walk(&mut v, &data.name(), &way.steps);
                let after = seen(&mut v);
                assert_eq!(after.1["format"], json!(true), "{what}");
                if way.is_back() {
                    assert_eq!(after, before, "{what}");
                }
                v.settle();
                assert_eq!(seen(&mut v), after, "{what}, settled");
                assert_eq!(states(&mut v), ["done"], "{what}");
            }
        }
    }
}

/// Closing drops the plan: one job makes it again, the file is shown as
/// written until it ends, and then formatted on the place left.
#[test]
fn a_file_that_was_closed_is_formatted_again_by_one_job() {
    for data in LARGE {
        for auto in OFF {
            for way in few(true) {
                let what = format!("{data:?} at {auto}: {}", way.name);
                let (mut v, gate) = formatted(data, auto);
                go_down(&mut v);
                let before = seen(&mut v);
                gate.close();
                walk(&mut v, &data.name(), &way.steps);
                assert_eq!(v.format(), data.held_back("pending"), "{what}");
                assert_eq!(states(&mut v), ["done", "running"], "{what}");
                gate.open();
                v.settle();
                assert_eq!(v.format(), data.formatted(), "{what}");
                assert_eq!(states(&mut v), ["done", "done"], "{what}");
                if way.is_back() {
                    assert_eq!(seen(&mut v), before, "{what}");
                }
            }
        }
    }
}

/// The reader leaves while the job runs, and is back before it ends.
#[test]
fn back_before_the_job_ends_the_file_waits_for_the_same_job() {
    for data in LARGE {
        for auto in OFF {
            for way in few(false) {
                let what = format!("{data:?} at {auto}: {}", way.name);
                let (mut v, gate) = viewer(data, auto);
                go_down(&mut v);
                let line = v.line();
                assert_eq!(choose(&mut v, true)["reason"], "pending");
                let job = plan_jobs(&mut v);
                let before = v.frame();
                walk(&mut v, &data.name(), &way.steps);
                assert_eq!(v.format(), data.held_back("pending"), "{what}");
                assert_eq!(plan_jobs(&mut v), job, "{what}");
                if way.is_back() {
                    assert_eq!(v.frame(), before, "{what}");
                }
                gate.open();
                v.settle();
                assert_eq!(v.format(), data.formatted(), "{what}");
                assert_eq!(states(&mut v), ["done"], "{what}");
                if way.is_back() {
                    assert_eq!(v.line(), line, "{what}");
                    let shown = v.body();
                    let row = data.row(usize::try_from(line).unwrap() - 2);
                    assert!(has_row(&shown, &row), "{what}: {shown:#?}");
                }
            }
        }
    }
}

/// The job ends while another document is shown.
#[test]
fn back_after_the_job_ended_the_file_is_formatted_in_the_first_frame() {
    for data in LARGE {
        for auto in OFF {
            for way in few(false) {
                let what = format!("{data:?} at {auto}: {}", way.name);
                let (mut v, gate) = viewer(data, auto);
                assert_eq!(choose(&mut v, true)["reason"], "pending");
                let (last, first) = way.steps.split_last().unwrap();
                walk(&mut v, &data.name(), first);
                gate.open();
                v.settle();
                walk(&mut v, &data.name(), std::slice::from_ref(last));
                assert_eq!(seen(&mut v).1["format"], json!(true), "{what}");
                assert_shown(&mut v, data, true, 1, &what);
                assert_eq!(states(&mut v), ["done"], "{what}");
            }
        }
    }
}

/// Closing the file cancels its job. The next one is started once.
#[test]
fn closed_while_the_job_runs_the_file_is_formatted_by_one_new_job() {
    for data in LARGE {
        for way in few(true) {
            let what = format!("{data:?}: {}", way.name);
            let (mut v, gate) = viewer(data, "never");
            assert_eq!(choose(&mut v, true)["reason"], "pending");
            walk(&mut v, &data.name(), &way.steps);
            assert_eq!(v.format(), data.held_back("pending"), "{what}");
            assert_eq!(states(&mut v), ["cancelled", "running"], "{what}");
            gate.open();
            v.settle();
            assert_shown(&mut v, data, true, 1, &what);
            assert_eq!(states(&mut v), ["cancelled", "done"], "{what}");
        }
    }
}

/// Written to behind the reader the file has a new plan to make, once.
#[test]
fn a_large_file_changed_behind_the_reader_is_formatted_by_one_new_job() {
    for data in LARGE {
        let (mut v, _gate) = formatted(data, "never");
        let (doc, other) = (v.path(&data.name()), v.path("other.md"));
        v.ok("doc.open", json!({"path": other}));
        v.write_file(&data.name(), &data.text(RECORDS + 1));
        v.ok("doc.reload", json!({"path": doc}));
        v.ok("doc.open", json!({"path": doc}));
        v.settle();
        assert_shown(&mut v, data, true, 1, "changed");
        assert_eq!(states(&mut v), ["done", "done"], "{data:?}");
    }
}

/// Chosen as written, under an option that formats: the file is not
/// formatted when one comes back, nor when a job ends that was started
/// before the choice, and no plan is made for a view that will not have it.
#[test]
fn a_file_chosen_as_written_stays_so_and_starts_no_job() {
    for data in LARGE {
        for way in few(false).into_iter().chain(few(true)) {
            for ended in [true, false] {
                let what = format!("{data:?}: {}, ended: {ended}", way.name);
                let (mut v, gate) = viewer(data, "never");
                v.set("format.auto", "always");
                assert_eq!(v.format(), data.held_back("pending"), "{what}");
                if ended {
                    gate.open();
                    v.settle();
                    assert_eq!(v.format(), data.formatted(), "{what}");
                }
                assert_eq!(choose(&mut v, false), data.as_written());
                walk(&mut v, &data.name(), &way.steps);
                assert_shown(&mut v, data, false, 1, &what);
                gate.open();
                v.settle();
                assert_shown(&mut v, data, false, 1, &what);
                assert_eq!(states(&mut v).len(), 1, "{what}");
            }
        }
    }
}
