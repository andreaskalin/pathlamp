# Closing the file finder takes "walking: N files" back

As a reader who opens the file finder and presses escape at once
I want the status line to be as it was
so that it does not tell of a walk that has long ended.

## Refinement

* **Found 2026-12-31** by a `ci` run: `escape_puts_a_scrolled_view_back_also_when_the_history_is_empty` (`crates/pathlamp-tui/tests/prompt_origin_entry.rs`) still had "walking: 0 files" on the status line 30 s after the finder was closed. Under load it fails about 2 times in 1,000, on `main` as well as on the branch it was found on, so it is older.
* **Cause** (read in the code): the finder says "walking: N files" while its walk runs, and takes the words back when the walk is done (`announce`, `refresh` and `tell` in `crates/pathlamp-tui/src/prompt/finder.rs`). `close` in `prompt.rs` replaces the finder, and a closed prompt takes no events, so when the prompt is closed before the walk has ended the words stay until something else sets a message.
* **Settled:** whatever closes the prompt (escape, enter, a script) takes the words back, and no other message.
* The comment in the test ("the walk may be told of a moment longer") believed that they go by themselves: with the mending the loop that waits is not needed and goes.

## Acceptance criteria

- [x] With a walk that has not ended, `prompt.abort` and `prompt.accept` leave no "walking:" on the status line; a refusal's message stays. Shown without depending on how fast the walk is.
- [x] The test above compares the screen at once, without waiting; 3,000 runs of it, 60 at a time, pass.

## Execution notes

* **Crates:** pathlamp-tui (`prompt.rs`, `prompt/finder.rs`). One implementer, test-first; the orchestrator reads the diff.
* **Points:** 1. **Model:** sonnet.

## Verification

* 2026-12-31: red `afe8f9a45`, fix `0eb44f585`. The words go in `mirror`, when no prompt is left to draw, and in `leave`, so also for a command line run over a finder. The test that failed passed 3,000 of 3,000 runs, 60 at a time, without its waiting loop (before: 6 of 3,000 failed on `main`).
* Left as it is: a script that opens another prompt over a finder that walks leaves the words until that prompt closes.
