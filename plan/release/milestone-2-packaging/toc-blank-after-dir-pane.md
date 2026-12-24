# The table of contents of a JSON file is not left blank

As a reader of a JSON file
I want its table of contents to fill in
so that I do not have to close and open it.

## Refinement

* **Found 2026-12-20** by pane-close-place and its review; older: with the
  table of contents opened, 30 ms, and the directory pane then opened and
  closed, it stays blank in 59 of 400 runs on `main`. With no pause, or no
  directory pane, in none.
* Likely, not shown: the outline job ends while the listing is the current
  document, and its result is lost.
* Beside it: `pane.open` and `pane.close` of the directory pane in one
  request leave the session in the directory, so that `j` then moves in a
  listing that is not shown. Reproduced on `main`.

## Acceptance criteria

- [x] The outline job's end is taken whichever document is current then;
      shown without waiting on a clock.
- [x] `pane.open` and `pane.close` in one request leave the session and the
      view as they were.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles** (P100).
  After pane-close-place.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-24)

* **The cause:** `refresh` in `crates/pathlamp-tui/src/toc.rs` hears
  `sym.upgraded` for the area's file and then asks `doc.outline` with no
  path, which is the current document's: the listing's, while the directory
  pane has the focus. The empty answer is kept, and the file is not another
  one on the way back. So the guess was close: the result is not lost in the
  core, the wrong document is asked. Source files too, with and without
  colour; markdown not (no job).
* **Also lost: implicit links.** `refresh` in
  `crates/pathlamp-tui/src/implicit.rs` drains the `doc.finished` events while
  the area's file is not current. On the way back from the pane it has asked
  already and the view lays nothing out: no links until something else does.
* **Right already** (guards): token colours and formatted JSON behind the
  pane; everything behind the help, another file, a listing in the document
  area and a results list, which give the area another document.
* **Second criterion:** met by reload-then-command; now a guard.
* **Files** in `crates/pathlamp-tui/tests/`: `toc_blank_after_dir_pane.rs`
  (19 red: `pane.close`, `pane.focus`, `doc.open`, `nav.back`, the contents
  opened afterwards), `toc_blank_after_dir_pane_guards.rs`,
  `toc_held_common/`, `job_gate_common/` (shared with marks-after-reopen).

## Settled by the orchestrator (2026-12-24)

* The hook `Session::hold_git_marks` for tests is accepted: hidden, as the
  other `hold_*` are.

**Verified (orchestrator, 2026-12-24):** one branch for marks-after-reopen and
toc-blank-after-dir-pane: `xtask red` passed; full `xtask ci` passed. The
acceptance tests are unchanged by the implementer; the diff was read by the
orchestrator. Links found in the background, lost the same way, are corrected
too. Left, from reading: a session without a client that closes and opens a
file in the lines of one user command may get marks of the old text.
