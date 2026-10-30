# Closing ext 1's mutants gaps

As a maintainer
I want a test for each behaviour `cargo mutants` showed untested in
ext 1's code
so that the milestone's new code is pinned down before it is ticked.

## Refinement

* **Found** on 2026-10-29 by `cargo mutants --in-diff` over ext 1's
  `src` changes (from the parent of 85353d9 to `main` at ed8a25a,
  without code 5's files), in two shards: 406 mutants, 253 caught, 44
  missed, 9 timeouts (counted as caught), 100 unviable. The missed ones
  in the core and ext crates were run again against the tests of
  `codeless` and `codeless-core` too, and stayed missed.
* **Gaps to close with tests** (one test per behaviour, not per mutant):
  * `codeless-core/src/commands/hooks.rs`: `newest_job` (three mutants)
    and `attributed`'s `>` (`>=`): a job that was running before a
    hook's `commands` follow-up began is not attributed to the hook, so
    a `job.finished` hook still runs for it.
  * `codeless-core/src/commands/user.rs:324` `written_program`: the
    error for a missing program names the program as written.
  * `codeless-core/src/commands/user.rs:248`: a `foreground` program
    with no `stdin` under a handover reads the terminal
    (`Input::Terminal`), not codeless's inherited stdin.
  * `codeless-ext/src/declare.rs` `Mode::name` and `one_of`: the names
    and the message listing the choices, as a reader sees them.
  * `codeless-ext/src/hooks.rs:104-109` `is_event_name`: the event-name
    rule at its edges (an empty part, a part with a character outside
    the rule, one dot versus two).
  * `codeless-ext/src/output.rs:73`: a request line of exactly
    `MAX_REQUEST_LINE` bytes is accepted; one byte more is refused.
  * `codeless-platform/src/spawn.rs:385` `capture`: output of exactly
    the limit is not `truncated`; one byte more is.
  * `codeless-term/src/input/mod.rs:311` `pause`: the `!` in its wait
    condition (pausing while the reader is not running returns at once;
    while it runs, only once it has acknowledged).
* **Accepted, no test** (record in "As built"): the Windows-only stubs
  (`tty.rs:277`, `signals.rs:419`; not compiled on Linux); the error
  branches for `EINTR`, `ESRCH`, `ETXTBSY` and `InvalidInput` in
  `spawn.rs` (`kill_group`, `kill`, `run`'s busy retry, `capture`),
  `input/mod.rs:252` and `tty.rs:139-140`, which need fault injection;
  `capture`'s buffer size (`64 * 1024`); and two with no observable
  effect: `jobs/mod.rs:320`'s guard (a job finished meanwhile has no
  follow-up left to run) and `hooks.rs:143`'s guard (with no
  subscription nothing is pending).
* Tests only: no behaviour changes. If a test shows a mutant is right
  and the code wrong, stop and report.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] Each gap above has a test that fails with its mutant applied
      (shown by `cargo mutants --in-diff` over the story's own diff, or
      by `cargo mutants -F <file> --re <name>` for the listed mutants:
      all caught).
- [x] The accepted survivors are listed in "As built" with the reason.

## As built

Tests only; no production code touched, and no test showed a real bug.
`cargo mutants -F` is the *examine regex* (the story's `-F <file>` is
`-f <file>`), so the runs below use `-f <file> -F '<pattern>'`, with
`-p <crate>` and `-j 4`. Every listed gap is caught.

Tests added:

* `crates/codeless-core/tests/hooks.rs`
  `a_job_running_before_a_hook_s_follow_up_is_not_attributed_to_it`: a
  slow `user.slow` job (job 3) is started while a `job.finished` hook
  (job 2, `stdout = "commands"`) is running, so it is the newest job when
  the hook's follow-up begins; its own finish still runs the hook (two
  hook jobs in all). Catches `newest_job` -> `None`, `Some(0)`, `Some(1)`
  and `attributed`'s `>` -> `>=`, `==`, `<`, and `attributed` ->
  `Default::default()`. (The newest job must not be the hook's own for the
  `>=` mutant to show, hence the order.)
* `crates/codeless-core/tests/user_commands.rs`
  `a_program_that_is_there_but_cannot_start_is_1004_naming_the_program_as_written`
  and `crates/codeless-core/tests/user_foreground.rs`
  `a_foreground_program_that_is_there_but_cannot_start_is_1004_naming_the_program_as_written`
  (an executable with a missing interpreter, `run` with an argument):
  `data.program` is the program as written. Catches `written_program` ->
  `String::new()` and `"xyzzy"`.
* `crates/codeless-core/tests/user_foreground.rs`
  `under_a_handover_a_program_with_no_stdin_declared_reads_the_terminal_not_codelesss_stdin`:
  runs itself again under `setsid -w` (no controlling terminal, stdin
  null, as `crates/codeless/tests/run.rs` does for `term.suspend`), where
  `Input::Terminal` cannot be opened and the run is 1004; codeless's own
  stdin would have started the program. Catches the `handover.is_some()`
  guard at `user.rs:248` -> `true` and `false`. Needs `setsid` (util-linux).
* `crates/codeless-ext/tests/declare.rs`
  `a_description_names_the_mode_as_the_configuration_writes_it` (catches
  `Mode::name` mutants) and
  `a_value_outside_the_choices_gets_a_message_listing_them_quoted`
  (catches `one_of` mutants).
* `crates/codeless-ext/tests/hooks.rs`
  `an_event_name_is_dotted_lower_case_words_and_the_edges_are_not_one`:
  well formed unknown names are kept with a warning; `a`, `a.`, `.a`,
  `a..b`, `a.b.`, upper case, a leading digit or underscore, `-`, space and
  a non-ASCII letter are errors and not loaded. Catches the `is_event_name`
  mutants.
* `crates/codeless-ext/tests/output.rs`
  `a_line_of_exactly_the_request_limit_is_accepted_and_one_byte_more_is_not`:
  catches `output.rs:73` `>` -> `>=`, `==`.
* `crates/codeless-platform/tests/spawn_run.rs`
  `output_of_exactly_the_limit_is_whole_and_one_byte_more_is_truncated`
  (limit 10; 9, 10 and 11 bytes on both streams): catches `capture`'s
  `n > room` mutants and its `min`/`saturating_sub` arithmetic.
* `crates/codeless-term/src/input/mod.rs`
  `pause_waits_for_a_running_reader_to_acknowledge_and_not_for_one_that_is_not_running`
  (inline; the two pause tests now take turns on a lock, as the pause
  state is the process's): with a reader running, `pause()` returns only
  with `paused` set (catches deleting the `!`); with the reader ended,
  `pause()` returns at once (a hang, bounded to 5 s, is the failure that
  catches `&&` -> `||`; that mutant also hangs the first half, so
  cargo-mutants reports it as a timeout, which counts as caught).

Runs (caught / missed / timeout / unviable):

* `-p codeless-core -f .../commands/hooks.rs -F 'newest_job|attributed' -- --test hooks`:
  7 mutants, 6 caught, 1 unviable.
* `-p codeless-core -f .../commands/user.rs -F 'user.rs:(248|324).*(foreground|written_program)' -- --test user_foreground --test user_commands`:
  4 mutants, 4 caught.
* `-p codeless-ext -f .../declare.rs -F 'Mode::name|one_of'`: 5 caught.
* `-p codeless-ext -f .../hooks.rs -F 'in is_event_name$'`: 5 caught.
* `-p codeless-ext -f .../output.rs -F 'in parse$'`: 4 caught.
* `-p codeless-platform -f .../spawn.rs -F 'in capture$'`: 9 mutants,
  5 caught, 4 missed (accepted, below).
* `-p codeless-term -f .../input/mod.rs -F 'in pause$'`: 2 mutants, 1
  caught, 1 timeout.

(The core runs pass `--test` because the `reload_watch` tests failed in the
unmutated baseline when another process held the inotify watches; they pass
when run alone.)

Accepted survivors, as listed above, all confirmed:

* `capture`: `64 * 1024` -> `+` (`spawn.rs:378`; the buffer size has no
  observable effect) and the `Interrupted` arm (`spawn.rs:387`, three
  mutants; needs fault injection).
* In the same file (seen in a whole-file run): the `ESRCH` and
  `InvalidInput` arms in `kill_group` and `kill` (`189`, `206`, `236`;
  the last is the non-Unix branch), and `run`'s `ExecutableFileBusy` retry
  (`334`, `336`); fault injection. Also `kill_group`'s `if !ended` (`197`,
  delete `!`): when it is skipped the child is reaped by the caller's
  `wait` instead, so nothing but a short-lived zombie differs. Not in the
  story's list; left, not tested.
* Not run, as the story says: the Windows-only stubs (`tty.rs:277`,
  `signals.rs:419`), `input/mod.rs:252` and `tty.rs:139-140` (fault
  injection), `jobs/mod.rs:320`'s guard and `hooks.rs:143`'s guard (no
  observable effect).

## Execution notes

* **Crates:** codeless-core, codeless-ext, codeless-platform,
  codeless-term (tests only).
* **Depends on:** the seven ext 1 stories.
* **Model:** sonnet.
