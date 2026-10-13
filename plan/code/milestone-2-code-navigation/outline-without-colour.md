# An outline without colour

As a reader on a terminal without colour, or a script talking to a
headless session
I want a source file's outline all the same
so that the contents pane and `] ]` do not depend on whether the
viewer paints tokens.

## Refinement

* Found 2026-10-12 by contents-pane-for-code and source-outline: an
  open `source` document's symbols come from its highlighting job,
  and only a client that paints colour starts that job
  (`crates/codeless-tui/src/tokens.rs`, `refresh` returns early
  otherwise). With `--color never` or `NO_COLOR` the contents pane of
  a source file stays empty for good, and `] ]` does nothing. In
  `serve --headless` with only `ctl` clients nobody starts a job, so
  `doc.outline` answers `complete: false` for ever.
* **Proposed (P50; for Andreas with the rest):** the session starts
  the job itself when it is asked for the outline of an open `source`
  document that has no symbols stored for its revision and no
  highlighting job running: `doc.outline` and `sym.outline` answer
  `complete: false` at once, as now, and `sym.upgraded` follows. One
  rule in core covers the viewer without colour, the headless session
  and any later client. The job is the ordinary one (its
  `doc.progressed` chunks go to whoever subscribed; a client that
  paints nothing ignores them). It is started at most once per
  document and revision by this path; a job the client starts later
  with a viewport cancels and replaces it, as any second job does.
  The alternative, rejected: the viewer starting the job whatever the
  colour, which leaves the headless case.
* The contents pane asks for the outline when a document is shown
  (`Toc::load`), so in the viewer the job starts with the document
  whether or not the pane is open; that is the point (`] ]` needs it
  too) and costs what colouring costs.
* A language without a rule file, or no language, starts no job: the
  answer is complete at once, `source: "none"`.
* Out of scope: extracting symbols without computing token spans (a
  cheaper pass for colourless clients; measure first, the rules cost
  3% of a pass, the pass itself is the cost).

## Acceptance criteria

- [x] In a session where nothing has called `Session::highlight`,
      `doc.open` of the Rust fixture then `doc.outline` answers
      `complete: false` and a highlighting job is running
      (`job.list`); after it is collected, `sym.upgraded` was
      published once and `doc.outline` is complete. The same through
      `sym.outline`.
- [x] Asking twice before the job finishes starts one job, not two;
      asking after it has finished starts none.
- [x] A client's own `Session::highlight` after the outline was asked
      for cancels the first job and the outline still completes, once.
- [x] A `.kt` file and a file with no language start no job and
      answer `complete: true` at once.
- [x] On the virtual client with colour off, `doc.open` of the fixture
      and `pane.open name=toc`: after the job the pane lists the
      definitions, and `view.goto target=heading direction=next`
      moves. `view.render` of the document area is what it was (no
      colour).
- [x] Black box: `codeless serve --headless`, `ctl doc.open`, then
      `ctl doc.outline` polled (or `--wait`, if the contracts give
      one for it) ends with `complete: true`.
- [x] Stability: with colour on, the number of highlighting jobs
      started for one opened document is what it was (the client's
      job and the outline's are not both run to the end: a test
      counts the jobs that end `done`).

## Execution notes

* **Crates:** codeless-core (`highlight.rs`, `commands/sym.rs`,
  `commands/doc.rs`), codeless-tui (tests; perhaps `tokens.rs`).
* **Commands:** doc.outline, sym.outline (they may start the job).
* **Depends on:** source-outline, contents-pane-for-code.
* **Model:** opus. Split roles: a command starts a job, and the
  client's job and the outline's meet in the main loop.

## As built (2026-10-13)

* Split roles: the tests of the story were written first by one agent
  and checked red; a second implemented without changing them.
* **The rule is in `commands/sym.rs`, in `asked()`**, which
  `doc.outline` and `sym.outline` share: when the outline of an open
  `source` document comes back not complete, `extract()` starts the
  document's highlighting job with no viewport, unless the job last
  started for the document is still `running` in the job table, or an
  outline has started one for this revision before
  (`Highlights::first_ask`). The answer is the one already made,
  `complete: false`; `sym.upgraded` comes from the job's `when_done`
  hook as for any highlighting job.
* `highlight::start` is split so that a command can start the job
  with a `Context` and not the whole registry: `Highlights::plan`
  (stops the job running, builds the worker and the hook),
  `Plan::spawn` on the jobs slot, `Highlights::started`. The
  `Highlights` slot keeps the bus it publishes `sym.upgraded` on.
  `Session::highlight` goes the same way and does what it did.
* **A document no symbol source reads is complete at once**
  (`Highlights::outline`): a language without a rule file, or no
  language, answers `source: "none"`, `complete: true` with nothing
  stored and starts no job.
* **Once per document and revision** holds also for a job that did
  not end `done`: after `job.cancel` of the outline's job the next
  outline starts no second one (`outline_without_colour_more.rs`,
  with its own red commit). A client's `Session::highlight` still
  completes the outline then. Closing the document forgets that it
  was asked, so a document opened again gets its job again.
* **The client asks for the outline after it has started its own
  job.** `view::follow` no longer reads `doc.outline`; `toc::refresh`
  does, when the area shows another document or revision than the one
  it last read for, and it runs after `tokens::refresh` wherever both
  are driven from (`dispatched`, and `Viewing::open`, which got the
  call). With colour on the outline's rule so finds the client's job
  running and starts none: one job per document shown, none cancelled
  (`crates/codeless-tui/tests/outline_one_job.rs`, its own red
  commit). `tokens::refresh` could not go first instead: it needs the
  viewport `follow` lays out. Without colour `tokens::refresh` starts
  nothing, drains the `doc.progressed` chunks it is sent and keeps
  none; the pane's `doc.outline` starts the job, the job's waker turns
  the loop, and `toc::refresh` reads the outline again after
  `sym.upgraded`, as contents-pane's "As built" describes.
* **Correction to the Refinement:** `serve --headless` did start the
  job before this story: its virtual client paints colour. The black
  box test is a stability test, and `serve` got no colour switch.
* The two "stability" tests for kt and no language
  (`crates/codeless-core/tests/outline_without_colour_stable.rs`) did
  not pass before the story: an open document with `source: "none"`
  answered `complete: false` until a job of its had been collected.
  They pass now.
* One earlier test changed, because it observes the outline's job:
  `source_outline.rs` asks `doc.outline` and then calls
  `Session::highlight` itself, so two workers reach its gate, not
  one. `toc_code.rs` stands as it was written.
* One given test was corrected by the orchestrator's ruling:
  `asking_after_the_job_has_finished_starts_none` compared `job.list`
  taken while the job ran with the list after it finished; it now
  expects that job `done`.
* **Limit:** after an outline's job was cancelled or failed, the
  outline stays `complete: false` until a client highlights the
  document (`Session::highlight`) or it is closed and opened again:
  the outline starts no second job for the revision.
* The outline's job has no viewport: it highlights from the top. A
  document's revision does not change while it is open today (only a
  directory's does), so "another revision" is reached only through
  close and open.
* **Verified by the orchestrator** (2026-10-13): red check 3 of 3,
  `cargo xtask ci`, stress 10 of 10, mutants on the diff 31 (26 caught,
  5 not viable), and a walk through in `tmux` with `NO_COLOR=1` (the
  pane fills, `] ]` steps, no colour sequence on screen, a jump to a
  markdown file shows its headings) and with colour.
