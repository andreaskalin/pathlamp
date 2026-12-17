# The turn that weaves found links in stays within a frame

As a reader of a large markdown file
I want the moment its links are found to cost no visible pause
so that scrolling stays smooth while the links appear.

## Refinement

* **Found 2026-12-17** by implicit-links-budget-on-runners (its as-built
  notes have the breakdown): the turn that collects the link-detection
  job and calls `reweave` (`crates/pathlamp-tui/src/view.rs`) takes
  61-95 ms in debug and 18-27 ms in release here on the 50 000-line
  document of `crates/pathlamp-tui/tests/implicit_links_budget.rs`:
  over one frame, against the hard rule (CLAUDE.md: no command blocks
  the main loop longer than a frame).
* **Where it goes (debug):** `Session::current_document` copies the
  whole 3.5 MiB document to weave the links in (15-28 ms;
  current-document-cost kept this one copy on purpose, as it was one
  turn); dropping the replaced document (6-14 ms); `keep` measures the
  changed block again (19-27 ms) and `slide` lays it out again
  (18-22 ms).
* **Options** (read before choosing; any change to a documented
  contract goes to the orchestrator): weave without a copy (links as
  an overlay, or move the document instead of cloning); drop the old
  document off the loop (a thread or a job); measure the changed block
  once for `keep` and `slide`.

## Acceptance criteria

- [ ] `cargo xtask bench` (release) holds the collect turn on the
      50 000-line document under one frame, 16 ms
      (`PATHLAMP_BENCH_WEAVE_MS`), red first; in `cargo xtask ci` the
      same test holds the loose layout bound.
- [ ] No behaviour change: the existing implicit-links tests pass
      unchanged.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles**
  (P100). Adjust before dispatch: measure, then choose.
* **Points:** 5. **Model:** sonnet (writer), sonnet or opus
  (implementer).

## Test (2026-12-17)

* The writer's red commit bc95ddb0 asserted 16 ms in release and 56 ms
  (3.5 frames) in debug. The orchestrator changed the premise: CI
  runners are about 6 times slower (implicit-links-budget-on-runners),
  so a frame bound in debug fails every CI run. As `fuzzy_budget`
  does, the frame is asserted when `PATHLAMP_BENCH_WEAVE_MS` is set,
  and `cargo xtask bench` sets 16 on its release build (a new bench
  step, `view.weave: `; `docs/execution-guide.md` says so). Red: the
  bench step fails today, 25 ms in release (the writer measured 18-32
  ms over 5 runs, all over 16).
* The writer's measurements in release (about 17 ms in the turn):
  `current_document` 7.1-7.4 ms (the clone 3.5, `weave` 3.8);
  `show_document!` dropping the old document 2.1-2.3 ms;
  `relayout_keeping` 7.1-7.3 ms (`keep` 3.9, `slide` 3.1-3.2). Chosen:
  (b) drop the old document off the loop and (c) measure the changed
  block once, both in pathlamp-tui only; (a) weaving without a copy
  touches the core and the document model, and comes only if (b) and
  (c) leave too thin a margin.
