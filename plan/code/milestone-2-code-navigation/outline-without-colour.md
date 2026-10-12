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

- [ ] In a session where nothing has called `Session::highlight`,
      `doc.open` of the Rust fixture then `doc.outline` answers
      `complete: false` and a highlighting job is running
      (`job.list`); after it is collected, `sym.upgraded` was
      published once and `doc.outline` is complete. The same through
      `sym.outline`.
- [ ] Asking twice before the job finishes starts one job, not two;
      asking after it has finished starts none.
- [ ] A client's own `Session::highlight` after the outline was asked
      for cancels the first job and the outline still completes, once.
- [ ] A `.kt` file and a file with no language start no job and
      answer `complete: true` at once.
- [ ] On the virtual client with colour off, `doc.open` of the fixture
      and `pane.open name=toc`: after the job the pane lists the
      definitions, and `view.goto target=heading direction=next`
      moves. `view.render` of the document area is what it was (no
      colour).
- [ ] Black box: `codeless serve --headless`, `ctl doc.open`, then
      `ctl doc.outline` polled (or `--wait`, if the contracts give
      one for it) ends with `complete: true`.
- [ ] Stability: with colour on, the number of highlighting jobs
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
