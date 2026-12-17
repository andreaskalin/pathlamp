# The weave turn lays the changed block out once and drops off the loop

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

- [x] The replaced document is dropped off the main loop, and the
      changed block is laid out once for `keep` and `slide`; no
      behaviour change (the existing tests pass unchanged).
- [x] **Split 2026-12-17** (stop rule: larger than its 5 points): the
      frame criterion (`cargo xtask bench` holds the collect turn under
      16 ms) moved to [weave-links-without-copy](weave-links-without-copy.md),
      with the copy and weave of the document (option a) and the
      rebuilt `selection::Source`.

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

## As built (2026-12-17)

**Where the turn goes**, release, measured with `Instant` in `reweave`
and `lay_out_keeping` (a scratch change, reverted): `current_document`
and what `reweave` does before the swap 7.5-10 ms (the clone and
`weave`); `show_document!` 2.1-2.4 ms, of which 1.6-1.7 ms is
`selection::Source::new` (it copies the 3.5 MiB text and finds its line
starts), not the drop; the drop of the replaced document 1.6-1.7 ms,
at the end of `reweave`, where its last `Arc` (the local copy of
`shown`) went; `relayout_keeping` 7.0-7.6 ms (`keep` 3.9, `slide`
3.1-3.2).

**(b) The replaced document is dropped on a thread of its own.**
`drop_aside` (`crates/pathlamp-tui/src/view.rs`) hands a value to a
short thread that drops it; `reweave` gives it the last reference to
the replaced document. A thread per reweave, not per turn: a reweave
happens once per collected detection job. `Document` is `Send` and
`Sync`. A unit test checks the value is dropped off the calling thread.

**(c) The changed pieces in the window are laid out once.** `Kept`
(`crates/pathlamp-tui/src/window.rs`) carries the window the view held.
`keep` lays out the changed pieces in it (from the first to the last,
those between included) with the window layout, reads their height
pass off that layout, and leaves it as the view's window, which the
forced slide then reuses as its previous layout; changed pieces
outside it are measured as before. Reading the heights off a layout
needs the layout crate's private `summarise`, so `pathlamp-layout` has
a new public function, `measure_laid_out(document, pieces, options,
layout, range)`: what `heights_pieces` gives, from the lines
`layout_pieces` made. Two property tests (`tests/heights.rs` on
markdown, `tests/pieces_props.rs` on cut lines) hold it equal to
`heights_pieces`. A first try laid out the whole old window (0..4, two
500-line paragraphs) and was no faster: the new window is 0..2.
`relayout_keeping` went from 7.0-7.6 ms to 3.9-4.4 ms (`keep` 3.9-4.2,
`slide` 0.15-0.2).

**Timings** of the bench test (`view.weave`), 10 release runs each,
`nice -n 15 taskset`, with the machine loaded (load average 9-24):

| | min | median | max |
|---|---|---|---|
| Before | 18 ms | 20 ms | 26 ms |
| After (b) | 16 ms | 18.5 ms | 31 ms |
| After (b) and (c), three sets | 13-14 ms | 14.5-15 ms | 30-40 ms |

**Not under a frame with margin.** The median is 14-15 ms, half the
runs over 16 ms on a loaded machine; the target (median 12 ms or less)
is not met, so (a) was not started. What is left in the turn: the
clone and `weave` in `current_document` (7.5 ms, (a), core), `keep`
laying out the 500-line paragraph (3.9 ms, needed once), and
`Source::new` in `show_document!` (1.6 ms). The last one is a
pathlamp-tui-only option not in the story: a reweave shows the same
text, so the view's `Source` could be kept instead of being made anew.
* Orchestrator, 2026-12-17: split as above (median 14.5-15 ms in
  release under load average 9-24, half the runs over 16 ms; what is
  left is the copy and weave, about 7.5 ms, which touches the core and
  the document model). `ci --affected` passed. Merged.
