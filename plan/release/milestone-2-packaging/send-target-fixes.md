# A send goes to the pane asked for, and only its target is rewritten

As a reader sending text to an agent's pane
I want the pane I paired last to be the one a send reaches, and a
resolved tmux target to change nothing but the target
so that text is never sent to another pane or left unsubmitted.

## Refinement

* **Found 2026-12-15** by the second opus review of the day's merges
  (rule 7, `docs/execution-guide.md`), in ext 3's send-panes-tmux and
  send-panes-zellij:
  1. **`Flow::Retarget` rewrites every later argument equal to the
     target** (`crates/pathlamp-core/src/commands/user.rs`, about line
     803; the calls are built in `crates/pathlamp-ext/src/send.rs`,
     about lines 275-294). A tmux target is any string not starting
     with `-`, so it can equal a fixed word of a later call: a window
     named `Enter`, `submit = true`, `user.send_tmux pane=Enter`
     resolves to `%5`, and `send-keys -t Enter Enter` becomes
     `send-keys -t %5 %5`: the agent gets the text "%5" and the prompt
     is never submitted. Only the value after `-t` may be rewritten
     (or the call builder takes a slot for the target).
  2. **Two pairings in flight: the last to finish wins.** `pair` in
     `crates/pathlamp-core/src/commands/send.rs` sets the pane and the
     recorded command in the job's follow-up. `user.send_pane
     tool=tmux pane=A` then `pane=B`: if A's job ends later, A
     overwrites B, and later sends go to A. A counter per tool drops a
     follow-up from an older pairing.
  3. **The panic hook's comments promise more than Rust gives**
     (`crates/pathlamp-term/src/lifecycle.rs`, `run_cleanups`,
     `IN_CLEANUPS`): a panic inside a cleanup aborts the process
     ("panicked while processing panic"), so the re-entry flag never
     acts; the comment says what really happens (the terminal is
     restored before the cleanups run). A comment only; no behaviour.
* Noted, not changed: on NFS `ENOLCK` can mean a lock table full for
  the moment, not missing `flock`; the fallback then drops the
  starters' exclusion (lock-file-edges's documented trade-off).

## Acceptance criteria

- [x] With a tmux target equal to a later call's fixed word (`Enter`,
      `paste-buffer`), only the target is rewritten: `send-keys -t %5
      Enter` is sent.
- [x] Two pairings of the same tool in flight end with the one started
      last, whatever order their jobs end in.
- [x] The comment in `lifecycle.rs` says what happens on a panic in a
      cleanup.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-ext, pathlamp-term (comment).
* **Points:** 2.
* **Split roles: yes** (it decides where text is pasted): opus writes
  the tests, sonnet implements.
* **Model:** opus (tests), sonnet (implementation).

## As built

* **Retarget:** `Flow::Retarget` now rewrites only the argument right
  after a `-t`. Chosen over a target slot in the call builders in
  `pathlamp-ext`: one small change in one place, and every tmux call
  that carries the target already passes it as `-t TARGET`.
* **Pairings:** `SendTargets.pairings` counts the pairings started per
  tool; the job's follow-up drops itself (pane and recorded command)
  when a later pairing of the tool has started. Zellij and tmux share
  `pair`, so both get the rule.
* **Panic comment:** `run_cleanups` says a panic in a cleanup aborts the
  process ("panicked while processing panic") after the terminal was
  restored. The `IN_CLEANUPS` re-entry flag could never act (only the
  hook calls `run_cleanups`, and a panic in the hook aborts), no test
  used it, so it is removed with its `Cell` import.
