//! An empty list of callers or callees, open in the viewer, whose
//! provider's job ends without an answer: cancelled, failed, or in state
//! `error`. The list then says that it was not answered. The provider is a
//! test double that the test holds; no external program is started. See
//! `list_fill_common`.

mod list_fill_common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use list_fill_common::*;
use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use serde_json::{Value, json};

/// How the run of the double ends once it is released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The reader cancels the job while the run is held.
    Cancel,
    /// The run fails: the job is done, with `failed` in its result.
    Fail,
    /// The run panics: the job ends in state `error`.
    Panic,
}

struct Double {
    end: End,
    runs: AtomicUsize,
    open: Mutex<bool>,
    opened: Condvar,
}

impl Double {
    fn release(&self) {
        *self.open.lock().unwrap() = true;
        self.opened.notify_all();
    }
}

impl Provider for Double {
    fn name(&self) -> &'static str {
        "double"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, _query: &Query) -> Answer {
        Answer::Later
    }

    fn later(&self, _query: &Query) -> Result<Vec<Hint>, String> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap();
        while !*open {
            open = self.opened.wait(open).unwrap();
        }
        drop(open);
        assert!(self.end != End::Panic, "the double panics");
        match self.end {
            End::Fail => Err("exited with 2".to_owned()),
            _ => Ok(Vec::new()),
        }
    }
}

/// When the list was asked for.
#[derive(Debug, Clone, Copy)]
enum Asked {
    /// With the project indexed: only the provider is awaited.
    Indexed,
    /// Before: the index has filled the list in meanwhile.
    WhileIndexing,
}

/// The commands, each with the word of its list.
const CALLS: [(&str, &str); 2] = [("sym.callers", "callers"), ("sym.callees", "callees")];

/// A viewer with the empty list of `command` for a name that is nowhere,
/// open, the provider running.
struct Listed {
    f: Fixture,
    double: Arc<Double>,
    word: &'static str,
    command: &'static str,
    history: usize,
}

fn listed((command, word): (&'static str, &'static str), end: End, asked: Asked) -> Listed {
    let mut f = two_open();
    let double = Arc::new(Double {
        end,
        runs: AtomicUsize::new(0),
        open: Mutex::new(false),
        opened: Condvar::new(),
    });
    f.view.session_mut().add_symbol_provider(double.clone());
    if let Asked::Indexed = asked {
        f.later("sym.index", json!({}));
        f.until_indexed();
    }
    f.command(&format!("{command} name=nosuch"));
    if let Asked::WhileIndexing = asked {
        f.until_indexed();
    }
    assert_eq!(f.current(), list(word, "nosuch"));
    assert_eq!(
        f.lines(),
        [format!(
            "no {word} of nosuch yet: an external index is still asked"
        )]
    );
    while double.runs.load(Ordering::SeqCst) == 0 {
        std::thread::yield_now();
    }
    let history = f.history_len();
    Listed {
        f,
        double,
        word,
        command,
        history,
    }
}

impl Listed {
    fn jobs(&mut self) -> Vec<Value> {
        let jobs = ok(&mut self.f.view, "job.list", json!({}));
        let jobs = jobs["jobs"].as_array().unwrap().iter();
        jobs.filter(|job| job["command"] == self.command)
            .cloned()
            .collect()
    }

    /// Ends the provider's job as the double says.
    fn end(&mut self) {
        match self.double.end {
            End::Cancel => {
                let job = self.jobs()[0]["job"].clone();
                ok(&mut self.f.view, "job.cancel", json!({"job": job}));
                self.double.release();
            }
            End::Fail | End::Panic => {
                self.double.release();
                let ended = self.f.until_ended();
                if self.double.end == End::Panic {
                    assert_eq!(ended["state"], "error", "{ended}");
                } else {
                    assert_eq!(ended["state"], "done", "{ended}");
                    assert!(ended["result"]["failed"].is_string(), "{ended}");
                }
            }
        }
    }

    /// The list says that it was not answered, where the reader was, and
    /// the provider was asked once.
    fn assert_not_answered(&mut self) {
        let lines = self.f.lines();
        let start = format!("no {} of nosuch", self.word);
        assert!(
            lines.len() == 1
                && lines[0].starts_with(&start)
                && lines[0].contains("not answered")
                && !lines[0].contains("still asked"),
            "{}: {lines:?}",
            self.command
        );
        assert_eq!(self.f.current(), list(self.word, "nosuch"));
        assert_eq!(self.f.here().1, 1);
        assert_eq!(self.f.history_len(), self.history);
        let screen = self.f.screen();
        assert!(
            screen.iter().any(|row| row.contains("not answered")),
            "{screen:?}"
        );
        assert_eq!(self.jobs().len(), 1, "{}: asked again", self.command);
        assert_eq!(self.double.runs.load(Ordering::SeqCst), 1);
    }
}

fn says_it_was_not_answered(end: End) {
    for asked in [Asked::Indexed, Asked::WhileIndexing] {
        for command in CALLS {
            let mut listed = listed(command, end, asked);
            listed.end();
            listed.assert_not_answered();
        }
    }
}

#[test]
fn a_list_whose_provider_s_job_the_reader_cancelled_says_it_was_not_answered() {
    says_it_was_not_answered(End::Cancel);
}

#[test]
fn a_list_whose_provider_failed_says_it_was_not_answered() {
    says_it_was_not_answered(End::Fail);
}

#[test]
fn a_list_whose_provider_s_job_ended_in_an_error_says_it_was_not_answered() {
    says_it_was_not_answered(End::Panic);
}

/// As a filling, which waits for the prompt that was opened over the
/// list. A failed provider's answer is not held back so: the session puts
/// a later answer in the list's place when its job is collected.
fn waits_for_an_open_prompt(end: End) {
    for command in CALLS {
        let mut listed = listed(command, end, Asked::Indexed);
        let before = listed.f.lines();
        listed.f.keys(&[":"]);
        listed.f.here();
        listed.end();
        listed.f.here();
        assert_eq!(listed.f.lines(), before, "under the prompt");
        listed.f.keys(&["esc"]);
        listed.f.here();
        listed.assert_not_answered();
    }
}

#[test]
fn an_open_prompt_delays_what_a_list_says_of_a_cancelled_job() {
    waits_for_an_open_prompt(End::Cancel);
}

#[test]
fn an_open_prompt_delays_what_a_list_says_of_a_job_that_ended_in_an_error() {
    waits_for_an_open_prompt(End::Panic);
}
