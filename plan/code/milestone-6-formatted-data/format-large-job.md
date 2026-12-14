# A large file is formatted as a job

## Refinement

As a reader opening a large JSON file
I want the viewer to stay responsive while it formats
so that a large log never freezes the screen.

* The draft of 2026-12-13 named 50 MB on one line; see the adjustment
  for what size is in reach.

## Adjusted (2026-12-14, against the code)

* **What exists and is reused.**
  * Jobs: `crates/pathlamp-core/src/jobs/mod.rs`. `Jobs::spawn(command,
    work)` runs `work` on a worker thread and returns the handle;
    `Jobs::when_done(number, hook)` runs a hook on the main thread
    when the job is collected, before its `finished` events; the
    worker reads `Worker::is_cancelled`. The highlighting job
    (`crates/pathlamp-core/src/highlight.rs`) is the pattern: a
    command name that is not dispatchable (`doc.highlight`), a slot
    with what is running per document, stopped when the document is
    closed or reloaded, its result handed to a store by `when_done`.
    The plan's job is `doc.format` and ends with `doc.finished`.
  * A finished job wakes the loop (`Session::set_job_waker`), and the
    client catches up after every turn; `crates/pathlamp-tui/src/tokens.rs`
    (`refresh`) and `toc.rs` show how a view picks up what a job
    left. The view asks `Session::format()` again while its state is
    `Pending`, and switches with the same `cursor_place` /
    `show_place` step `view.format` uses, so the reader's place is
    kept by source offset.
  * Budget tests: a file named `*_budget.rs` is run alone by the
    runner (`docs/execution-guide.md`, Budgets);
    `crates/pathlamp-tui/tests/search_keystroke_budget.rs` and
    `linked_document_budget.rs` show the form (a loose bound, a debug
    build, a loaded machine).
* **What the story got wrong or left open.**
  * **Two costs, and the job removes only one.** (1) The plan: one
    pass over the whole text. That is what becomes a job, above a
    size (`INLINE_BYTES`, a constant in
    `crates/pathlamp-core/src/format.rs`, measured: start at 256 KiB).
    (2) The layout: a source line is one block and its rows are built
    whole, on the main thread, at every change of width
    (`pathlamp_layout::layout_window` lays out whole blocks). A job
    does not help there. So a **cap on the length of one line**: the
    option `format.max_line` (registered by view-format-command;
    default 1 MiB, question 4 in [notes.md](notes.md)). A document
    with a longer line is `TooLong { bytes }`: shown as written, with
    `reason: "too_long"` and the message `not formatted: a line of
    <N> bytes is longer than format.max_line`. The story measures the
    layout of a line at the cap in the budget test and lowers the
    default if the turn does not fit; it writes the numbers into
    [notes.md](notes.md).
  * **What is then in reach:** a one-line file up to the cap; an
    indented file or a JSON Lines log of any size the viewer opens
    today (the window lays out only the lines near the screen; a JSON
    Lines plan stores nothing per line and needs no job at all). The
    draft's "50 MB one-line file" is not: it is shown as written.
  * **Not this story's, but its test may find it:** reading the code,
    a very large one-line file is as heavy unformatted when it wraps
    (one block, hundreds of thousands of rows). If opening the file
    *as written* breaks the frame budget, report it: it becomes a bug
    story in release 2.
  * `view.format` while the job runs returns `formatted: false`,
    `reason: "pending"` and `job`, so a script can `job.wait`; the
    automatic start (format-auto) starts the job when the document is
    shown.
  * A reload or a close cancels the job (as `Highlights::stop` does);
    a new revision starts a new one. A cancelled job leaves no plan.
  * **`cargo xtask stress`** is part of the verification (a job, a
    worker thread, the view switching on a later turn).
* **Files touched:** `crates/pathlamp-core/src/format.rs` (the job,
  `Pending`, `TooLong`, the cap), `commands/doc.rs` or wherever
  close and reload stop the highlighting job (to stop this one);
  `crates/pathlamp-tui/src/format.rs` and `view.rs` (the pending
  state, the switch after a turn); `crates/pathlamp-config/src/lib.rs`
  (remove `format.max_line`'s "Not yet in effect.");
  `crates/pathlamp-tui/tests/format_budget.rs` (new),
  `crates/pathlamp-core/tests/format_job.rs` (new);
  `xtask/src/runner.rs` only if the budget test is not named
  `*_budget`.
* **Split roles:** no. The main loop is not changed: the job system
  and the turn after a job exist. If the implementer finds the loop
  must change, the story stops.

## Acceptance criteria

- [ ] A JSON document larger than `INLINE_BYTES` gets its plan from a
      job: `view.format` returns at once with `reason: "pending"` and
      the job's id; `job.wait` on it returns; then `view.info` says
      `formatted: true` (tested through the dispatcher and through
      `pathlamp ctl … --wait` or `job.wait`).
- [ ] Until the job is done the view shows the file as written; when
      it is done the view switches, and the source offset the cursor
      was on is on screen.
- [ ] **Budget test (`format_budget.rs`, red first):** the turn that
      opens a 1 MiB one-line JSON file, the turn that starts
      formatting it, and the turn that switches the view each stay
      within the bound.
- [ ] A document with a line longer than `format.max_line` is shown
      as written; `view.format` says `reason: "too_long"` and the
      message line says why.
- [ ] Closing or reloading the document while the job runs cancels
      it (`job.status` says `cancelled`), and no plan of the old
      revision is used.
- [ ] A 20 MB JSON Lines file opens formatted with no job, and
      scrolling it stays within the budget.
- [ ] The measured numbers (plan time, layout time at the cap, the
      chosen `INLINE_BYTES` and default cap) are in
      [notes.md](notes.md); `cargo xtask stress` passes.

## Execution notes

* **Depends on:** view-format-command; format-auto for the automatic
  start.
* **Points:** 5.
* **Split roles:** no.
* **Model:** sonnet.

## As built

* `crates/pathlamp-core/src/format.rs`: `Formats::make(registry,
  document)` (public, for the client's `view.format`) and
  `Formats::make_current` (for `Session::format`, which does not copy
  the document when the answer is known). `Format` gains `Pending {
  job, longest }` and `TooLong { bytes }`. A document with a line over
  `format.max_line` is `TooLong` (the longest line is found from the
  text store's line table, once per revision and cap). Above
  `INLINE_BYTES` (256 KiB) the plan is a job, command name `doc.format`
  (ends with `doc.finished`, not dispatchable); the worker makes the
  plan, and a `Jobs::when_done` hook stores it. JSON Lines never gets a
  job. `Session::hold_formatting` (hidden, as `hold_highlighting`) lets a
  test hold the worker.
* Close (`doc.close`) and reload (`replace` in `commands/doc.rs`) call
  `cancel_formatting`: the job is cancelled and what was made dropped;
  a job cancelled by `job.cancel` is noticed (the table says not
  running) and started again on the next ask.
* `crates/pathlamp-tui`: `DocView` has `format_pending` (the job) and
  `format_reason`; `take_format` holds what the session made. `refresh`
  (in `catch_up`, after `follow_config`) asks `Session::format()` while
  pending and switches with `set_document_format`, the step
  `view.format` uses, so the place is kept by source offset. A document
  opened by `format.auto` and not chosen for is decided again on the
  plan when the job is done (an indented file with a long string
  stays as written). `view.format` returns `reason` `pending` with
  `job`, or `too_long`; `view.info.format` has the reason without `job`.
* Tests: `crates/pathlamp-core/tests/format_job.rs`,
  `crates/pathlamp-tui/tests/format_large_job.rs`,
  `crates/pathlamp-tui/tests/format_budget.rs`. The tui tests poll
  `job.status` (`job.wait` needs a socket); the core test uses
  `wait_job`.
* **The default cap of 1 MiB does not fit a frame** (measurements in
  [notes.md](notes.md)): the contract default is unchanged here and the
  budget test sets `format.max_line` to 128 KiB for the one-line case.
  Deciding the default is the orchestrator's.
* **Existing slowness, not fixed:** a one-line file that wraps, as
  written, is as heavy (above).
* Docs: `docs/configuration.md`, `docs/user-guide.md`,
  `docs/commands.md` (generated); "Not yet in effect." is off
  `format.max_line`.

**Default lowered by the orchestrator (2026-12-14):** `format.max_line`
is 65 536 bytes (64 KiB), not 1 MiB. The layout of one formatted line
is not a job and costs about 15 ms per 64 KiB in a release build
(76 ms debug), so 64 KiB is the largest measured size within a frame.
P97's question 4 said "lowered if the budget test says so". A longer
minified line shows as written with `reason` `too_long`; raising the
cap needs the line's layout to stop being one block (a later story).
