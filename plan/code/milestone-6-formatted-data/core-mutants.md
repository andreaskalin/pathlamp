# Formatting in the core is tested where mutants survive

As a developer
I want code 6's code in `pathlamp-core` and `pathlamp-layout` tested
where mutation testing found it untested
so that a broken outline cache or job hold cannot pass the suite.

## Refinement

* **Found by code 6's milestone-end mutants run** (2026-12-16, on
  `main` a293fa45): `pathlamp-layout` 1 missed of 60, `pathlamp-core`
  14 missed of 114 (`pathlamp-config`'s two mutants do not build).
* **Where:** `pathlamp-layout` `format.rs` `spaced` (`>` → `>=`);
  `pathlamp-core` `data_outline.rs` `DataOutlines::known` (both `&&`),
  `close` (returns `None` or `Some(0)`), `hold` (does nothing);
  `format.rs` `Formats::of` (`>` → `>=`, the threshold), `Formats::hold`,
  `is_data` (always true; `&&` → `||`), `plan_of` (`+` → `*`);
  `session.rs` `hold_formatting`, `hold_outlining` (do nothing);
  `commands/doc.rs` `outline_depth` (always 1), `data_anchors`
  (`len() <= INLINE_BYTES` guard always true). The `hold` mutants say
  no test shows a job's result is kept while a newer one runs, or
  dropped when the document closes.
* **Rule:** tests through dispatch or the public API, asserting what a
  reader or script notices; a test failing on today's code is a bug:
  stop and report it.

## Acceptance criteria

- [x] Each survivor is killed by a test or shown equivalent (reason
      here); the orchestrator reruns `cargo mutants --iterate` on the
      two crates.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-layout (tests). No behaviour:
  one agent. **Points:** 5 (3 before the tui part). **Model:** sonnet.

## As built (2026-12-16)

Tests in `crates/pathlamp-core/tests/format_job.rs` and
`data_outline.rs` kill 11 of 15 (held format and outline jobs stay
running; a line exactly at `format.max_line` is formatted; an invalid
document's line and column; closing cancels the outline job and a
reopened file gets a fresh outline; a reload re-anchors on a level-3
key; a large never-outlined document gives no heading stage and starts
no job; a changed depth or a cancelled job is replaced). Equivalent:
`pathlamp-layout` `spaced` `k > 0` → `>= 0` (a row's first piece never
follows a colon in a valid plan); `is_data` always true and its `&&`
(`make` repeats both checks; a guard test added). No bug found. Waits
for the orchestrator's `--iterate` rerun to tick.

## Second part: `pathlamp-tui` (2026-12-16 evening)

The tui run, stopped at 19:25 with part of its 159 mutants tested,
left 17 survivors: `format.rs` `info` (`&&`), `decide` (`>` → `>=`,
the `format.auto` threshold), `refresh` (`!=`); `toc.rs`
`Toc::reached` (`<` → `<=`) and `Toc::step` (the count guard, `>`,
`<`, `-`: moving by n entries at the ends); `view.rs`
`DocView::outline_place` (`==`, `&&`) and `follow` (`==`, `!=`,
`&&`). Same rule; the rest of the tui run's survivors are added when
it finishes. Points 3 → 5.

### Second part, as far as it got (2026-12-16 evening)

Tests in `crates/pathlamp-tui/tests/format_survivors.rs`,
`toc_between_entries.rs`, `toc_same_line.rs`: 8 killed (`decide` at
exactly `format.auto_min_line`; `Toc::step` moving n entries; the
outline place after a heading step). Equivalent: `refresh`'s `!=` (only
a stored job id nothing reads), `Toc::step` `>`→`>=` and `<`→`<=`, and
`Toc::reached` `<`→`<=` (no entry is on that line in those branches).
**Open (5):** `info`'s `&&` (probably equivalent: needs `NotData`
while a data kind is still set); `outline_place`'s `&&` (needs a stale
placed offset after a relayout); `follow`'s four (`view.rs` 1804,
1805, 1812): a test must change the file under the loop and let the
viewer sync without `doc.reload`.

### Rerun (2026-12-17)

`--iterate` on `pathlamp-core` at main 39b09d51: 14 tested, 12 caught,
2 missed (`is_data` always true and its `&&`, equivalent above). On
`pathlamp-layout`: no survivors. The `pathlamp-tui` rerun decides the
open five.

### Second part, the rest (2026-12-17)

The `--iterate` rerun on `pathlamp-tui` (main 39b09d51) left four
missed mutants; the other survivors of the second part now time out
(caught). Each was applied by hand, the test seen to fail, and
reverted.

* `format.rs` `info`, `&&` to `||` in `asked && !formatted`: equivalent.
  It differs only when `format_reason` is set while the reader has not
  asked. The only way there is `renew_format` flipping `format_asked`
  off for a `NotData` plan after a reload; but `NotData` means the new
  text is not data by the same `Kind::of` (same path, language and
  text) that `data_kind` asks, and `info` is read after the new
  document is shown, so `info` is `None` for it and the reason is
  never reached. Every other path sets the reason only while asked
  (`set_document_format` clears it when not asked).
* `format.rs` `refresh`, `!=` to `==`: equivalent, as found before. The
  job id stored in `format_pending` is read only by `refresh` itself
  (storing the same id again is a no-op) and by `view.format`, which
  has `take_format` overwrite it from its own fresh plan just before
  it reads it. Whether the stored id is the old or the new one, the
  view stays pending and the reply is the same.
* `view.rs` `DocView::outline_place`, `&&` to `||`: killed by
  `after_a_relayout_the_entry_is_the_one_the_cursor_row_is_in_not_the_one_stepped_to`
  in `toc_same_line.rs`. A heading step leaves the cursor placed at
  the start of `beta`; `view.resize` to 30 columns lays the line out
  again, the cursor stays on row 2, which now shows `alpha` only, and
  the pane must select `alpha`. With `||` the stale placed offset is
  kept and `beta` is selected.
* `view.rs` `follow`, `&&` to `||` (the reload check on the renewed
  plan): killed by
  `a_reload_of_a_large_file_shown_as_written_starts_no_formatting_job`
  in `format_survivors.rs`. A large JSON file opened as written
  (`format.auto` never) is rewritten and reloaded; no formatting job
  may start (the held hook counts them), and `view.format` then
  starts one. With `||` the reload made a plan for a document nobody
  asked to see formatted, which started a job.


## Verified (2026-12-17)

`cargo mutants --iterate` on `pathlamp-tui` at main 9a9bb222, with the
tests of the second part's rest merged: no missed mutants (the core
and layout reruns in the morning left only the listed equivalents).
Ticked.
