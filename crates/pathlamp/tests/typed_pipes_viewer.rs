//! `pathlamp <(command)` and a named pipe on the command line, in the
//! viewer on a terminal: what arrives is shown as it arrives, and keys
//! are answered whatever the writer does (story
//! process-substitution-opens).
//!
//! `bash` makes the `<(…)`, as at a reader's prompt. Where the test
//! decides when something is written, the command is a `cat` of a pipe
//! that the test writes to. Every wait has a limit; every program ends
//! with the test.
#![cfg(unix)]

mod common;
mod typed_pipes_common;

use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Screen};
use typed_pipes_common::*;

/// How long the viewer may take to end after `q`: it waits for no writer.
const QUIT: Duration = Duration::from_secs(5);

/// A name that says the kind, one that says nothing known, and none.
const NAMES: [&str; 3] = ["p.md", "p.unknownext", "p"];

#[track_caller]
fn wait_for(harness: &Harness, what: &str, text: &str) {
    if let Err(error) = harness.wait_for(|screen| screen.contains(text), LIMIT) {
        panic!("{what}: {text:?} was never shown: {error}");
    }
}

/// Keys are answered: the `:` prompt opens, shows what is typed, and
/// closes. The viewer is on the terminal first (its status line is
/// there), so that the terminal itself does not echo the keys.
#[track_caller]
fn answers_keys(harness: &Harness, what: &str) {
    let up = |screen: &Screen| screen.rows().last().is_some_and(|row| !row.is_empty());
    if let Err(error) = harness.wait_for(up, LIMIT) {
        panic!("{what}: the viewer is not there: {error}");
    }
    harness.send_keys(":").unwrap();
    harness.send_keys("typed").unwrap();
    wait_for(harness, what, ":typed");
    harness.send_keys("\x1b").unwrap();
    if let Err(error) = harness.wait_for(|screen| !screen.contains(":typed"), LIMIT) {
        panic!("{what}: the prompt stayed: {error}");
    }
}

#[track_caller]
fn quit(harness: &Harness, what: &str) {
    harness.send_keys("q").unwrap();
    match harness.wait_exit(QUIT) {
        Ok(status) => assert_eq!(status.exit_code(), 0, "{what}"),
        Err(error) => panic!("{what}: `q` did not end it: {error}"),
    }
}

/// From the first of several files to the second, by the list that is
/// behind it.
#[track_caller]
fn to_the_second(harness: &Harness, what: &str) {
    harness.send_keys("H").unwrap();
    wait_for(harness, what, "results:args");
    harness.send_keys("\t").unwrap();
    harness.send_keys("\t").unwrap();
    harness.send_keys("\r").unwrap();
}

/// The bash words for `cat` of a pipe the test writes to.
fn cat_of(pipe: &str) -> String {
    format!("<(exec cat '{pipe}')")
}

// `<(command)`.

#[test]
fn a_substitution_is_shown() {
    let place = Place::new();
    let harness = place.view("exec $V <(printf 'from the command\\n')");
    wait_for(&harness, "the viewer", "from the command");
    quit(&harness, "the viewer");
}

#[test]
fn two_substitutions_are_shown_one_after_the_other() {
    let place = Place::new();
    let harness = place.view("exec $V <(printf 'from one\\n') <(printf 'from two\\n')");
    wait_for(&harness, "the first", "from one");
    to_the_second(&harness, "the list");
    wait_for(&harness, "the second", "from two");
    quit(&harness, "the viewer");
}

#[test]
fn a_substitution_before_a_file_is_shown_and_so_is_the_file() {
    let place = Place::new();
    let harness = place.view("exec $V <(printf 'from the command\\n') other.md");
    wait_for(&harness, "the first", "from the command");
    to_the_second(&harness, "the list");
    wait_for(&harness, "the second", "beside");
    quit(&harness, "the viewer");
}

#[test]
fn a_substitution_after_a_file_is_shown() {
    let place = Place::new();
    let harness = place.view("exec $V other.md <(printf 'from the command\\n')");
    wait_for(&harness, "the first", "beside");
    to_the_second(&harness, "the list");
    wait_for(&harness, "the second", "from the command");
    quit(&harness, "the viewer");
}

/// Standard input holds something else, which nobody opens.
#[test]
fn a_substitution_is_shown_while_standard_input_is_a_pipe_too() {
    let place = Place::new();
    let (stdin, mut feed) = place.feed("stdin");
    feed.write("not asked for\n");
    let line = format!("exec $V <(printf 'from the command\\n') < '{stdin}'");
    let harness = place.view(&line);
    wait_for(&harness, "the viewer", "from the command");
    answers_keys(&harness, "the viewer");
    quit(&harness, "the viewer");
}

#[test]
fn a_substitution_is_shown_as_it_arrives_and_keys_are_answered_meanwhile() {
    let place = Place::new();
    let (from, mut feed) = place.feed("from");
    let harness = place.view(&format!("exec $V {}", cat_of(&from)));
    answers_keys(&harness, "nothing written");
    feed.write("part one\n");
    wait_for(&harness, "the writer has paused", "part one");
    answers_keys(&harness, "the writer has paused");
    feed.write("part two\n");
    wait_for(&harness, "the writer has gone on", "part two");
    assert!(harness.screen().contains("part one"));
    drop(feed);
    answers_keys(&harness, "the writer has ended");
    quit(&harness, "the writer has ended");
}

/// What `ps` tells of the processes with `words` in their command line and of
/// those they started, their state too.
fn processes_with(words: &str) -> String {
    let listed = Command::new("ps")
        .args(["-axo", "pid,ppid,pgid,stat,command"])
        .output();
    let listed = match listed {
        Ok(listed) => String::from_utf8_lossy(&listed.stdout).into_owned(),
        Err(error) => return format!("ps: {error}"),
    };
    let field = |line: &str, at: usize| line.split_whitespace().nth(at).map(str::to_owned);
    let theirs = listed.lines().filter(|line| line.contains(words));
    let pids: Vec<_> = theirs.filter_map(|line| field(line, 0)).collect();
    let is_one = |line: &&str| (0..2).any(|at| field(line, at).is_some_and(|p| pids.contains(&p)));
    listed.lines().filter(is_one).collect::<Vec<_>>().join("\n")
}

/// A command that never ends: `q` ends the viewer at once, and the pipe
/// with it, so that the command is told by its next write. It ignores the
/// hangup of the terminal, which would end it too.
#[test]
fn q_ends_the_viewer_and_the_pipe_of_a_command_that_never_ends() {
    let place = Place::new();
    // Bounded all the same, so that it cannot outlive a failing test by
    // much: 400 rounds of 50 ms.
    let harness = place.view(
        "exec $V <(trap '' PIPE HUP; n=0; \
         while [ $n -lt 400 ] && printf 'round\\n' 2>/dev/null; do n=$((n+1)); echo $n > rounds; sleep 0.05; echo $n > slept; done; \
         echo $n > ended)",
    );
    let read = |name: &str| std::fs::read_to_string(place.path(name)).unwrap_or_default();
    let rounds_begun = || read("rounds");
    wait_for(&harness, "the viewer", "round");
    answers_keys(&harness, "the command goes on");
    quit(&harness, "the command goes on");
    let at_quit = rounds_begun();
    // Told apart when it does not end: one that goes on has a reader of its
    // pipe left, one that stands still was itself ended or is held up.
    let give_up = Instant::now() + LIMIT;
    let rounds = loop {
        // The last word: the shell of macOS (bash 3.2) writes there too what
        // the `printf` that failed has left in its buffer.
        let ended = read("ended");
        if let Some(Ok(rounds)) = ended.split_whitespace().last().map(str::parse::<u32>) {
            break rounds;
        }
        assert!(
            Instant::now() < give_up,
            "the command has not ended: {:?} rounds when the viewer had, {:?} now, slept after {:?}; \
             it left {ended:?}, and its processes:\n{}",
            at_quit.trim(),
            rounds_begun().trim(),
            read("slept").trim(),
            processes_with("> rounds")
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(rounds < 400, "the pipe was open to the end");
}

// Named pipes.

/// Runs `case` for each of `NAMES`; all the failures at once.
fn for_each_name(case: impl Fn(&str) + Sync) {
    let failed: Vec<&str> = std::thread::scope(|scope| {
        let cases: Vec<_> = NAMES
            .iter()
            .map(|&name| (name, scope.spawn(|| case(name))))
            .collect();
        cases
            .into_iter()
            .filter_map(|(name, case)| case.join().is_err().then_some(name))
            .collect()
    });
    assert!(failed.is_empty(), "failed, see above: {failed:?}");
}

#[test]
fn a_named_pipe_alone_is_shown_as_it_arrives() {
    for_each_name(|name| {
        let place = Place::new();
        let (_, mut feed) = place.feed(name);
        let harness = place.view(&format!("exec $V {name}"));
        feed.write("part one\n\n");
        wait_for(&harness, name, "part one");
        feed.write("part two\n");
        wait_for(&harness, name, "part two");
        answers_keys(&harness, name);
        quit(&harness, name);
    });
}

#[test]
fn a_named_pipe_first_of_two_is_shown_as_it_arrives() {
    for_each_name(|name| {
        let place = Place::new();
        let (_, mut feed) = place.feed(name);
        let harness = place.view(&format!("exec $V {name} other.md"));
        feed.write("part one\n\n");
        wait_for(&harness, name, "part one");
        feed.write("part two\n");
        wait_for(&harness, name, "part two");
        to_the_second(&harness, name);
        wait_for(&harness, name, "beside");
        quit(&harness, name);
    });
}

#[test]
fn a_named_pipe_second_of_two_is_shown_as_it_arrives() {
    for_each_name(|name| {
        let place = Place::new();
        let (_, mut feed) = place.feed(name);
        let harness = place.view(&format!("exec $V other.md {name}"));
        wait_for(&harness, name, "beside");
        to_the_second(&harness, name);
        feed.write("part one\n\n");
        wait_for(&harness, name, "part one");
        feed.write("part two\n");
        wait_for(&harness, name, "part two");
        quit(&harness, name);
    });
}

/// Nobody has opened the pipe for writing, so an open of it waits.
#[test]
fn keys_are_answered_before_a_named_pipe_has_a_writer() {
    for_each_name(|name| {
        let place = Place::new();
        let pipe = place.pipe(name);
        let harness = place.view(&format!("exec $V {name}"));
        answers_keys(&harness, name);
        let _writer = waiting_writer(&place, &pipe, "at last\n");
        wait_for(&harness, name, "at last");
        quit(&harness, name);
    });
}

#[test]
fn q_ends_the_viewer_on_a_named_pipe_that_never_has_a_writer() {
    for_each_name(|name| {
        let place = Place::new();
        place.pipe(name);
        let harness = place.view(&format!("exec $V {name}"));
        answers_keys(&harness, name);
        quit(&harness, name);
    });
}

// The kind. What is markdown is shown without its asterisks.

#[test]
fn a_substitution_is_markdown_by_its_first_text() {
    let place = Place::new();
    let harness = place.view("exec $V <(printf '# Head\\n\\nsome **bold** words\\n')");
    wait_for(&harness, "the viewer", "some bold words");
    quit(&harness, "the viewer");
}

#[test]
fn a_named_pipe_is_markdown_by_its_name() {
    let place = Place::new();
    let (_, mut feed) = place.feed("p.md");
    let harness = place.view("exec $V p.md");
    answers_keys(&harness, "nothing written");
    feed.write("some **bold** words\n");
    wait_for(&harness, "the viewer", "some bold words");
    quit(&harness, "the viewer");
}

// `/dev/stdin` is `-`.

#[test]
fn dev_stdin_is_shown_as_it_arrives() {
    let place = Place::new();
    let (stdin, mut feed) = place.feed("stdin");
    let harness = place.view(&format!("exec $V /dev/stdin < '{stdin}'"));
    feed.write("part one\n");
    wait_for(&harness, "the viewer", "part one");
    answers_keys(&harness, "the writer has paused");
    feed.write("part two\n");
    wait_for(&harness, "the viewer", "part two");
    quit(&harness, "the viewer");
}

// `-F` looks whether it fits on a screen, and does not take the text
// from the viewer or from what it prints: as on standard input.

#[test]
fn f_prints_a_substitution_that_fits_and_exits() {
    let place = Place::new();
    let harness = place.view("exec $V -F <(printf 'first\\nlast\\n')");
    let status = harness.wait_exit(LIMIT).unwrap();
    let screen = harness.screen();
    assert_eq!(status.exit_code(), 0, "{screen}");
    assert_eq!(&screen.rows()[..2], ["first", "last"], "{screen}");
    assert!(!harness.modes().unwrap().alternate_screen);
}

#[test]
fn f_shows_a_substitution_of_a_screenful_in_the_viewer_before_it_has_ended() {
    let place = Place::new();
    let (from, mut feed) = place.feed("from");
    let harness = place.view(&format!("exec $V -F {}", cat_of(&from)));
    let lines: String = (1..=40).map(|n| format!("line {n}\n")).collect();
    feed.write(lines);
    wait_for(&harness, "the viewer", "line 1");
    assert!(harness.modes().unwrap().alternate_screen);
    answers_keys(&harness, "the writer has paused");
    quit(&harness, "the viewer");
}
