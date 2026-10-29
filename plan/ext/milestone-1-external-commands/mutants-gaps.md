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

- [ ] Each gap above has a test that fails with its mutant applied
      (shown by `cargo mutants --in-diff` over the story's own diff, or
      by `cargo mutants -F <file> --re <name>` for the listed mutants:
      all caught).
- [ ] The accepted survivors are listed in "As built" with the reason.

## Execution notes

* **Crates:** codeless-core, codeless-ext, codeless-platform,
  codeless-term (tests only).
* **Depends on:** the seven ext 1 stories.
* **Model:** sonnet.
