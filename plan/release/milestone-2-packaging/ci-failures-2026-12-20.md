# Four tests that failed in the CI run of 2026-12-20

As a developer
I want the tests of 2026-12-19 to hold on every runner
so that a red job means a bug.

## Refinement

* **Found 2026-12-20** in GitHub run 50602164190 on `main` (8723639d),
  the first with the reload stories. Four jobs failed, each on its own
  cause. (At first none was thought to be in the product; the layout one
  led to a bug there.)
* **`macos`:** five tests of `crates/pathlamp-tui/tests/reload_then_jump.rs`
  (`a_followed_change_…`). Their fake tree watcher reports the file by the
  path of the temporary directory, which on macOS goes through a symlink,
  while the session has the real path, so the change is nobody's.
  Reproduced on Linux with `TMPDIR` set to a symlink to a directory.
* **`multiplexer-smoke`:** the tmux and the zellij test of
  `crates/pathlamp/tests/mux_smoke.rs` wait for "94%" after a resize from
  80x24 to 60x20 at the end of the document. Since relayout-keeps-place a
  resize that changes the width keeps the text the cursor is on, so the
  last line stays on the screen: 83/84, 99%. Before, the two last lines
  went off it. The expectation and the two `resized` snapshots are old.
  Reproduced here with tmux. The job is not part of `ci --affected`.
* **`linux-musl`:** the property `anything_lays_out_validly`
  (`crates/pathlamp-layout/tests/props.rs`), a random case:
  ``md = "a`\u{1b164}`\u{9cb}"``, width 5. The helpers `cells` and
  `width` in `tests/common/mod.rs` measure the line as one string; since
  join-within-run the layout measures each style run on its own, as it is
  drawn, so the mark after the code span has its own cell.
* **`linux-arm64`:** `a_full_history_of_a_rewritten_file_is_found_within_the_budget`
  (`crates/pathlamp-nav/tests/full_history_budget.rs`) took 4182 ms, bound
  4000, debug. The other jobs: 1409 to 2336 ms.

## Acceptance criteria

- [x] `reload_then_jump` passes with `TMPDIR` set to a symlink.
- [x] `cargo xtask mux-smoke` passes, and the snapshots show the last line
      of the document after the resize.
- [x] (The layout case moved to table-cell-width-per-run: the corrected
      helpers show a real bug in tables.)
- [x] The history budget's bound is set from measurements, with the reason
      in the test's comment, and still fails on what it guards.
- [x] The four jobs pass in the next CI run.

## Execution notes

* **Crates:** tests only, in pathlamp-tui, pathlamp and pathlamp-nav
  (`xtask red --allow-none`).
* **Points:** 3. **Model:** sonnet.

## As built (2026-12-20)

* **`reload_then_jump`:** confirmed. With `TMPDIR` a symlink, five tests
  failed (cursor and top (0, 0) against the jump alone's); the viewer
  now canonicalises the file's path, as the other tests of the directory
  do their roots. All nine pass both ways, and so do the whole
  pathlamp-tui and pathlamp-core suites with the symlinked `TMPDIR`: no
  other test has the weakness.
* **`mux_smoke`:** the expectation is "99%" and the two `resized`
  snapshots show lines 32 to 40, the last line of the document, at
  83/84 99%. Run with tmux 3.8 (the pin is 3.5a, so `--any-version`)
  and zellij 0.45.1: six tests pass.
* **Layout:** the case is a test of its own (`a_mark_after_a_code_span_has_its_own_cell`
  in `props.rs`), red: `every_offset_maps_to_a_cell` fails. Measuring
  `cells` and `width` per style run makes it and the property pass
  (20 000 cases, release), but three tests of `table_graphemes.rs`
  then fail, rightly: a table pads such a cell for too few cells. That is
  a bug in the product, so all of it is in table-cell-width-per-run.
* **History budget:** the debug bound is 6 s (was 4 s); the reason and
  the measurements are in the test's comment, which also had figures
  that did not hold (4.9 s and 0.57 s) and now has the measured ones.

Orchestrator, 2026-12-20: `ci --affected` passed, the six multiplexer tests
passed (tmux 3.8, not the pinned version), `reload_then_jump` passed with a
symlinked `TMPDIR`. No behaviour (`xtask red --allow-none`). Merged; ticked
after the next CI run.

Ticked 2026-12-20: every job passed in run 50621026059 (8eebf349).
