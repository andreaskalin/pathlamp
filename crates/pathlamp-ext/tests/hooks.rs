//! Hooks, the pure part: the `[hooks."<event>"]` tables, the events
//! the core publishes, the rate limit and the recursion guard's
//! bookkeeping.

use std::time::{Duration, Instant};

use pathlamp_ext::hooks::{self, Causes, Guard, RateLimit};
use pathlamp_ext::{Mode, Stdin, Stdout};
use proptest::prelude::*;
use serde_json::json;

const SECOND: Duration = Duration::from_secs(1);

fn causes(hooks: &[&str]) -> Causes {
    hooks.iter().map(|hook| (*hook).to_owned()).collect()
}

#[test]
fn a_hook_table_has_the_five_fields_of_a_command_and_is_named_by_its_event() {
    let parsed = hooks::parse(
        "[hooks.\"doc.opened\"]\n\
         run = \"~/bin/on-open --quiet\"\n\
         mode = \"filter\"\n\
         stdin = \"document\"\n\
         stdout = \"commands\"\n\
         timeout = \"2s\"\n",
    );
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands.len(), 1);
    let hook = &parsed.commands[0];
    assert_eq!(hook.name, "doc.opened");
    assert_eq!(hook.run, "~/bin/on-open --quiet");
    assert_eq!(hook.mode, Mode::Filter);
    assert_eq!(hook.stdin, Some(Stdin::Document));
    assert_eq!(hook.stdout, Stdout::Commands);
    assert_eq!(hook.timeout.as_deref(), Some("2s"));
}

#[test]
fn a_hook_s_job_is_named_after_its_event() {
    assert_eq!(hooks::job_command("doc.opened"), "hook:doc.opened");
}

#[test]
fn every_event_the_core_publishes_is_in_the_catalogue_and_loads_silently() {
    for event in [
        "doc.opened",
        "doc.closed",
        "doc.reloaded",
        "doc.progressed",
        "doc.finished",
        "dir.finished",
        "job.finished",
        "search.progressed",
        "search.finished",
        "sym.progressed",
        "sym.finished",
        "sym.upgraded",
        "user.finished",
    ] {
        assert!(hooks::is_published(event), "{event}");
        let parsed = hooks::parse(&format!("[hooks.\"{event}\"]\nrun = \"x\"\n"));
        assert_eq!(parsed.issues, [], "{event}");
        assert_eq!(parsed.commands.len(), 1, "{event}");
    }
}

#[test]
fn an_unknown_event_is_a_warning_on_its_line_and_the_hook_is_kept() {
    let parsed = hooks::parse(
        "[hooks.\"doc.opened\"]\nrun = \"a\"\n\n[hooks.\"no.such.event\"]\nrun = \"b\"\n",
    );
    let names: Vec<&str> = parsed.commands.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["doc.opened", "no.such.event"]);
    assert_eq!(parsed.issues.len(), 1, "{:?}", parsed.issues);
    let issue = &parsed.issues[0];
    assert_eq!(issue.line, 4);
    assert!(issue.message.starts_with("warning:"), "{}", issue.message);
    assert!(issue.message.contains("no.such.event"), "{}", issue.message);
    assert!(issue.message.contains("kept"), "{}", issue.message);
}

#[test]
fn an_event_of_the_contract_nobody_publishes_yet_warns_too() {
    for event in ["nav.moved", "sel.changed", "session.closing"] {
        assert!(!hooks::is_published(event), "{event}");
        let parsed = hooks::parse(&format!("[hooks.\"{event}\"]\nrun = \"x\"\n"));
        assert_eq!(parsed.commands.len(), 1, "{event}");
        assert_eq!(parsed.issues.len(), 1, "{event}");
        assert!(parsed.issues[0].message.starts_with("warning:"));
    }
}

#[test]
fn a_name_that_cannot_be_an_event_is_an_issue_and_is_not_loaded() {
    let parsed = hooks::parse(
        "[hooks.\"Doc.Opened\"]\nrun = \"a\"\n[hooks.opened]\nrun = \"b\"\n\
         [hooks.\"doc.opened\"]\nrun = \"c\"\n",
    );
    let names: Vec<&str> = parsed.commands.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["doc.opened"]);
    let lines: Vec<usize> = parsed.issues.iter().map(|i| i.line).collect();
    assert_eq!(lines, [1, 3], "{:?}", parsed.issues);
    assert!(parsed.issues[0].message.contains("Doc.Opened"));
    assert!(!parsed.issues[0].message.starts_with("warning:"));
}

#[test]
fn an_unquoted_event_name_is_an_issue_that_says_to_quote_it() {
    let parsed = hooks::parse("[hooks.doc.opened]\nrun = \"a\"\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 1, "{:?}", parsed.issues);
    assert!(
        parsed.issues[0].message.contains("[hooks.\"doc.opened\"]"),
        "{}",
        parsed.issues[0].message
    );
}

#[test]
fn a_plain_value_under_hooks_is_an_option_and_not_a_hook() {
    let parsed = hooks::parse("[hooks]\nrate_limit = 5\n[hooks.\"doc.opened\"]\nrun = \"a\"\n");
    assert_eq!(parsed.issues, []);
    assert_eq!(parsed.commands.len(), 1);
}

#[test]
fn a_filter_hook_without_a_timeout_is_an_issue_and_is_not_loaded() {
    let parsed = hooks::parse("[hooks.\"doc.opened\"]\nrun = \"a\"\nmode = \"filter\"\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 1);
    assert!(
        parsed.issues[0].message.contains("hooks.\"doc.opened\""),
        "{}",
        parsed.issues[0].message
    );
    assert!(parsed.issues[0].message.contains("timeout"));
}

#[test]
fn a_hook_s_bad_field_is_reported_as_a_command_s_is() {
    let parsed = hooks::parse("[hooks.\"doc.opened\"]\nrun = \"a\"\nstdout = \"screen\"\n");
    assert_eq!(parsed.commands, []);
    assert_eq!(parsed.issues.len(), 1);
    assert_eq!(parsed.issues[0].line, 3);
    assert!(
        parsed.issues[0]
            .message
            .contains("hooks.\"doc.opened\".stdout"),
        "{}",
        parsed.issues[0].message
    );
}

#[test]
fn commands_and_hooks_in_one_file_are_read_apart() {
    let text = "[commands.x]\nrun = \"a\"\n[hooks.\"doc.opened\"]\nrun = \"b\"\n";
    let commands = pathlamp_ext::parse(text);
    let hooks = hooks::parse(text);
    assert_eq!(commands.issues, []);
    assert_eq!(hooks.issues, []);
    assert_eq!(commands.commands[0].name, "x");
    assert_eq!(hooks.commands[0].name, "doc.opened");
    assert_eq!(hooks.commands[0].run, "b");
}

#[test]
fn the_rate_limit_drops_the_events_beyond_it_in_a_second_and_admits_again_after() {
    let mut limit = RateLimit::default();
    let start = Instant::now();
    let admitted = (0..25)
        .filter(|_| limit.admit("doc.opened", start, 20))
        .count();
    assert_eq!(admitted, 20);
    assert!(!limit.admit("doc.opened", start + SECOND / 2, 20));
    assert!(limit.admit("doc.opened", start + SECOND, 2));
    assert!(limit.admit("doc.opened", start + SECOND, 2));
    assert!(!limit.admit("doc.opened", start + SECOND, 2));
}

#[test]
fn the_rate_limit_counts_each_hook_apart() {
    let mut limit = RateLimit::default();
    let now = Instant::now();
    assert!(limit.admit("doc.opened", now, 1));
    assert!(!limit.admit("doc.opened", now, 1));
    assert!(limit.admit("job.finished", now, 1));
}

#[test]
fn an_event_caused_by_a_hook_may_not_run_that_hook_but_may_run_another() {
    let by = causes(&["doc.opened"]);
    assert!(!hooks::may_run("doc.opened", &by));
    assert!(hooks::may_run("doc.closed", &by));
    assert!(hooks::may_run("doc.opened", &Causes::new()));
}

#[test]
fn what_a_hook_and_another_asked_for_runs_the_hook_and_what_comes_of_it_does_not() {
    let (one, other) = (causes(&["a.a", "a.b"]), causes(&["a.b", "a.c"]));
    let both = one.clone().or(&other);
    assert_eq!(both, other.clone().or(&one));
    assert!(hooks::may_run("a.a", &both) && hooks::may_run("a.c", &both));
    assert!(!hooks::may_run("a.b", &both), "each was caused by it");
    let with_a_reader = both.clone().or(&Causes::new());
    assert!(hooks::may_run("a.b", &with_a_reader));
    // The hooks that asked are causes of what comes of it all the same.
    let run = with_a_reader.of_a_run("a.d");
    assert_eq!(run, causes(&["a.a", "a.b", "a.c", "a.d"]));
}

#[test]
fn what_has_two_causes_at_once_runs_neither() {
    let both = causes(&["a.a"]).and(&causes(&["a.b"]));
    assert_eq!(both, causes(&["a.a", "a.b"]));
    assert_eq!(both.clone().and(&Causes::new()), both);
}

#[test]
fn the_events_of_a_hook_s_job_are_caused_by_the_hook_until_it_has_finished() {
    let mut guard = Guard::default();
    guard.started("j3", causes(&["doc.opened"]));
    let job = json!({"job": "j3", "command": "hook:doc.opened", "state": "done"});
    assert_eq!(
        guard.causes("user.progressed", &json!({"job": "j3"})),
        causes(&["doc.opened"])
    );
    assert_eq!(guard.causes("job.finished", &job), causes(&["doc.opened"]));
    assert_eq!(guard.causes("user.finished", &job), causes(&["doc.opened"]));
    // Its own finished event was the last of it: the job is forgotten.
    assert_eq!(guard.causes("user.finished", &job), Causes::new());
    assert_eq!(
        guard.causes("job.finished", &json!({"job": "j4"})),
        Causes::new()
    );
    assert_eq!(
        guard.causes("doc.opened", &json!({"path": "/a"})),
        Causes::new()
    );
}

proptest! {
    /// A burst of `n` events at one instant runs the hook `min(n, limit)` times.
    #[test]
    fn a_burst_admits_the_limit(n in 0usize..100, limit in 1u64..40) {
        let mut rate = RateLimit::default();
        let now = Instant::now();
        let admitted = (0..n).filter(|_| rate.admit("a.b", now, limit)).count();
        prop_assert_eq!(admitted as u64, (n as u64).min(limit));
    }

    /// Whatever the times, no second holds more than twice the limit
    /// (two windows can meet in one), and an event a full second after
    /// the last admitted one is always admitted: dropped events are
    /// never queued, so nothing builds up.
    #[test]
    fn no_backlog_builds_and_no_second_holds_more_than_two_windows(
        gaps in proptest::collection::vec(0u64..400, 1..200),
        limit in 1u64..10,
    ) {
        let mut rate = RateLimit::default();
        let start = Instant::now();
        let mut at = start;
        let mut admitted = Vec::new();
        let mut last: Option<Instant> = None;
        for gap in gaps {
            at += Duration::from_millis(gap);
            let quiet = last.is_none_or(|last| at >= last + SECOND);
            let ran = rate.admit("a.b", at, limit);
            if quiet {
                prop_assert!(ran, "an event after a quiet second is admitted");
            }
            if ran {
                admitted.push(at);
                last = Some(at);
            }
        }
        for (i, from) in admitted.iter().enumerate() {
            let within = admitted[i..].iter().take_while(|t| **t < *from + SECOND).count();
            prop_assert!(within as u64 <= 2 * limit);
        }
    }
}

#[test]
fn an_event_name_is_dotted_lower_case_words_and_the_edges_are_not_one() {
    // Unknown but well formed: kept, with a warning.
    for name in ["a.b", "a.b.c", "x_1.y2", "no.such_event.at3"] {
        let parsed = hooks::parse(&format!("[hooks.\"{name}\"]\nrun = \"x\"\n"));
        assert_eq!(parsed.commands.len(), 1, "{name}");
        assert_eq!(parsed.issues.len(), 1, "{name}");
        assert!(parsed.issues[0].message.starts_with("warning:"), "{name}");
    }
    // Not an event name: an error, not loaded.
    for name in [
        "a", "a.", ".a", "a..b", "a.b.", "A.b", "a.B", "a.1b", "_a.b", "a.b-c", "a.b c", "a.é",
    ] {
        let parsed = hooks::parse(&format!("[hooks.\"{name}\"]\nrun = \"x\"\n"));
        assert_eq!(parsed.commands, [], "{name}");
        assert_eq!(parsed.issues.len(), 1, "{name}");
        assert!(
            !parsed.issues[0].message.starts_with("warning:"),
            "{name}: {}",
            parsed.issues[0].message
        );
    }
}
