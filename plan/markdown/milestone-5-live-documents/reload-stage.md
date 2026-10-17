# The stage that found the place, reported by core

As a reader
I want the status line's `reloaded; place found by heading` to be
what the session actually did
so that I can trust it when it says the cursor may have moved, and
trust its silence when it does not.

Written 2026-10-15 from reload-in-the-viewer's "As built": the session
drops the stage (`re_anchor_location` keeps only the anchor), so the
client infers it from the new text, and the inference can mislabel: a
line-number fallback that lands on a line holding the snippet by chance
reads as found by text, and says nothing.

**OK by Andreas on 2026-10-17 (P61).** The orchestrator applied the
contract text below to `docs/command-signatures.md`; the subagent does
not touch the contract files.

## Refinement

* *What exists.* `codeless_nav::anchor::re_anchor(…) -> (usize,
  Stage)` with `Stage { Exact, Snippet, Heading, Line }`;
  `re_anchor_location(…) -> Location` applies it to `pos` and
  `view.top_line` and drops both stages. `Open::reload(document,
  old_headings, new_headings)` re-anchors the current location, the
  history and the marks; `doc.reload` (`commands/doc.rs`) returns
  `DocInfo` and publishes `doc.reloaded` with `path` and `revision`.
  The viewer's `reload.rs` subscribes to `doc.reloaded` in process,
  and `found_by`/`stage` read the stage off the new text (four unit
  tests pin the inference).
* *Pure.* `re_anchor_location` returns the stage of `pos` beside the
  location (`(Location, Stage)`, or a small struct); the top line's
  stage is not reported (the cursor is what the reader follows).
  `Stage` serialises as `exact`, `text`, `heading`, `line` (`Snippet`
  is `text`: that is the word the status line and the configuration
  docs use).
* *Core.* `Open::reload` keeps the stage of the **current location**
  when it is in the reloaded document, and `None` otherwise (a reload
  of a document that is not current moves no cursor the reader sees;
  history entries and marks each have their own stage, not reported).
  `doc.reload`'s result carries it as `stage?`, and `doc.reloaded`'s
  data as `stage?`, absent in the same case.
* *Client.* `reload.rs::refresh` reads `stage` from the event's data
  instead of inferring: `reloaded` for `exact` and `text`, `reloaded;
  place found by heading` / `by line` for the others; `found_by` and
  `stage` go, with their unit tests, replaced by tests on the event's
  data. The message's words do not change, so `reload_viewer.rs`
  passes as it is, and gains the case the inference got wrong: a
  rewrite where the old line number lands on a line that happens to
  hold the snippet, after the text and the heading are gone, says `by
  line`.
* *Contract text proposed* (the orchestrator applies it on Andreas's
  OK; the subagent does not touch the contract files):
  * `docs/command-signatures.md`, the `doc.reload` row, Result: "the
    document's info with the new `revision`, one higher, also for an
    unchanged file, and `stage` (`exact`, `text`, `heading` or `line`:
    how the current location was found again in the new text, when it
    is in the document; absent otherwise); publishes `doc.reloaded`
    (`path`, `revision`, `stage?`). …" (the rest of the row unchanged).
  * `docs/command-api.md` names events only (`doc.reloaded` is in its
    list); no change there. `docs/configuration.md` ("Files that
    change") says what the stage means, in the story.
* No key, no option.

## Acceptance criteria

- [x] `re_anchor_location` returns the stage of `pos`, and the four
      stages serialise as `exact`, `text`, `heading`, `line`.
- [x] After `doc.reload` of the current document, the result's `stage`
      and the `doc.reloaded` event's `stage` are `exact` for an
      unchanged file, `text` for lines inserted above with the
      surrounding bytes changed, `heading` when the line is gone and
      the heading survives, and `line` when neither does; a reload of
      an open document that is not current has no `stage`.
- [x] On the virtual client, the status line after a reload says
      `reloaded; place found by line` when the session fell back to the
      line number although the landing line holds the snippet; the
      client's inference is removed.
- [x] Every test of `reload_viewer.rs` passes unchanged.

## Execution notes

* **Crates:** codeless-nav (`anchor.rs`: the stage returned), codeless-
  core (`commands/open.rs`: `Open::reload` returns it; `commands/
  doc.rs`: the field in the result and the event), codeless-tui
  (`reload.rs`: read, not inferred). Tests: `crates/codeless-nav/tests/
  anchor.rs`, `crates/codeless-core/tests/reload.rs`, `crates/
  codeless-tui/tests/reload_viewer.rs`.
* **Commands:** `doc.reload` (a field in the result), the `doc.reloaded`
  event (a field in the data). **Contract:** yes, the addition above;
  waits for Andreas.
* **Depends on:** re-anchor, reload-in-the-viewer (done), and the OK.
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no.

## As built (2026-10-17)

* `codeless_nav::Stage::name()` gives `exact`, `text`, `heading`,
  `line`; no serde dependency was added to the pure crate.
  `re_anchor_location` returns `(Location, Stage)`, the stage of `pos`.
* `Open::reload` returns `Option<(&Document, Option<Stage>)>`: the stage
  of the current location when it is in the reloaded document. `doc.rs`
  has a `ReloadInfo` (the `DocInfo` flattened, plus `stage?`) as the
  result of `doc.reload`, and `doc.reloaded` carries `stage` in the same
  case.
* The viewer's `reload.rs` builds its message from the event's data
  (`message`); `found_by`, `stage` and their four unit tests are gone.
  The status line takes the last event for the current path.
* Two existing core tests in `tests/reload.rs` compared whole values
  that now carry `stage` (the event's data, and `doc.reload`'s result
  against `doc.info`); they now compare the fields they were about.
  `reload_viewer.rs` has one added test and no changed one.
* `docs/configuration.md` ("Files that change") says what the stage
  means. The doc.reload command description in code names the field;
  `docs/` has no generated command reference yet, so nothing to
  regenerate.

## Verified by the orchestrator (2026-10-17)

Rebased on `main` after viewport-layout-cursor: red check 3 of 3,
`cargo fmt --check`, clippy and `cargo xtask ci` pass (a first run
failed once in `blank_rows_property`, which passed alone and on the
rerun of the whole suite, under load from a parallel build). The three
test corrections in "As built" are to the implementer's own red tests
and an older whole-value comparison. Merged.
