# Keeping the place

As a reader
I want my position in a document to be found again after a reload,
by exact offset, then text, then heading, then line
so that a file changing underneath me never throws me back to the
top.

## Refinement

* Re-anchoring order, exactly as given in the milestone design
  notes: (1) the exact offset, if the text immediately surrounding
  it is unchanged; (2) the anchor's stored text snippet, matched
  against the new revision; (3) the nearest surviving heading's
  slug; (4) the nearest line number, as a last resort.
* Operates on `Location`'s `anchor` field — "the nearest heading's
  slug and a short text snippet" from the document model — which the
  `reload` story's new revision now needs applied. `reload` only
  produces the new revision; this story is what consumes the anchor
  on top of it.
* Stage 1 ("surrounding text unchanged") is a cheap direct
  comparison: a window of source text immediately before and after
  the old offset still matches the new revision at the same offset,
  checked before falling back to snippet search.
* Stage 2 (snippet search) looks for the anchor's stored text
  snippet in the new revision. An occurrence is a whole line: the
  snippet from a line start, after leading whitespace, to the line
  end (a snippet cut from a longer line counts where it starts the
  trimmed line), so `inserted 1` is not found inside `inserted 10`.
  When one block added or removed is all that changed, a line in common
  at the top of both texts keeps its number, and else one in common at
  the bottom moves with the end of the text. When more changed, the
  first needs its neighbour below in common too, and the second eight
  lines above it (reanchor-twin-below).
  Of several occurrences the one whose neighbours above and below
  agree best with the old line's is taken, and of equally good ones
  the one nearest to the old place moved by what was inserted or
  removed above it; one that agrees better with another old line is
  that line's own. With no neighbour in common, only a text that each
  revision has once is found; otherwise stage 3 decides. A blank line
  is found as itself the same way. (Changed 2026-12-19 by
  reanchor-repeated-line in release 2, packaging; before, an ambiguous
  match always fell through to stage 3. Stage 1 gives way when stage 2
  finds the line elsewhere with a neighbour beside it.)
* The function lives in `codeless-nav`, beside `Location`, and works
  on the model only: text, source ranges and heading slugs. It is
  therefore the same for markdown, source files and any later kind of
  document. History entries, marks and the current view position all
  call it after a reload.

## Adjusted (2026-10-15, against the code)

Checked against `main` at `96a4297`, with reload adjusted the same day.

* **What exists and is reused.** `Location { path, pos, anchor?,
  view? }` and `Anchor { heading_slug?, snippet }` are in
  `codeless-model` (P16), not in `codeless-nav`; nothing sets `anchor`
  today. `View { top_line, hscroll }` is what the client reports with
  `nav.update`, and `view::follow` (`codeless-tui/src/view.rs`) shows
  the current document at `location.pos.line` with `view.top_line` at
  the top whenever the generation changed: so once the location is
  re-anchored, the screen follows without a viewer change. The
  holders of locations are all in `commands/open.rs::Open`: the
  current `location`, the `HistoryStack` (`codeless-nav`), the `Marks`
  (`codeless-nav`, with the `'` mark `set_previous`). Headings of a
  markdown document come from `codeless_markdown::outline(&document)`
  (`slug`, `pos`); a `source` document's "headings" are its
  definitions in the `Highlights` store, present only after its job
  ran. `codeless-nav` depends on model, fs and text, not on markdown,
  so it cannot compute slugs itself. `TextStore` gives `line_text`,
  `line_count`, `resolve_range`; `codeless_nav::line_start(document,
  line)` exists. The reload story's `Open::reload` keeps the line as
  `replace_derived` does; this story replaces that with the four
  stages.
* **What the story got wrong.** "Beside `Location` in `codeless-nav`":
  `Location` is in the model; the function still goes in
  `codeless-nav`, which is the right crate (pure in practice, it
  already holds history and marks). "Operates on `Location`'s `anchor`
  field … which the reload story's new revision now needs applied":
  nothing fills `anchor` before a reload, and filling it on every
  `nav.update` would cost a slug lookup per cursor move. Instead the
  anchor is **made from the old revision at reload time**, which is
  still in memory then, and the re-anchored location carries it in
  `anchor`, so `nav.history` and `mark.get` show how a place was found
  again. `codeless-text` is not changed.
* **Where the work goes.**
  1. *Pure, `crates/codeless-nav/src/anchor.rs`*: plain data in, plain
     data out. `Headings = [(slug: String, offset: usize)]` in
     document order, supplied by the caller. `anchor_of(old: &TextStore,
     headings: &Headings, offset) -> Anchor`: `snippet` is the text of
     the line `offset` is on, trimmed, cut to at most 120 bytes on a
     character boundary (an empty line takes the nearest non-empty
     line above, else the empty snippet); `heading_slug` is the last
     heading at or before `offset`. `re_anchor(old: &TextStore, new:
     &TextStore, old_headings, new_headings, offset) -> (usize, Stage)`
     with the four stages in order: (1) *exact*: `offset <= new.len()`
     and the 64 bytes before and after `offset` (less at the ends,
     on character boundaries) are equal in both texts; (2) *snippet*:
     the snippet occurs exactly once in `new` as a whole trimmed line
     (a cut snippet: as the start of one); the new offset is that
     occurrence plus the offset's distance into the old snippet
     (clamped to the snippet); two or more occurrences, or none, fall
     through; (3) *heading*: the anchor's slug is in `new_headings`;
     the new offset is that heading's; (4) *line*: the start of the
     old line number, or of the last line when `new` is shorter. The
     stage is returned so tests and the viewer's message can name it.
     `re_anchor_location(old, new, …, &Location) -> Location` applies
     it to `pos` and, when `view` is set, to `view.top_line` by
     re-anchoring the start of that line the same way, so the screen
     stays on the same section and not only the cursor; `hscroll` is
     kept; `anchor` is filled. Positions come out as full `Pos` through
     `new.pos_at(offset)` (whatever `codeless-text` names it).
  2. *Composition, `commands/doc.rs`, in `doc.reload`*: before
     `Open::reload`, core builds the headings of the old and the new
     revision: `codeless_markdown::outline` for a markdown document;
     for a `source` document the definitions the `Highlights` store has
     for the old revision (names made unique as `doc.outline` does)
     and nothing for the new one (its job has not run), so stage 3
     cannot hit for code and stage 2 carries it; `text` and `table`
     documents have none. Then `Open::reload(document, re_anchor)`
     re-anchors the current location when it is of that path, every
     history entry of that path (`HistoryStack` gets a `map_path` or
     `entries_mut`), every mark of that path and the `'` mark
     (`Marks` likewise). Locations of other documents are not touched.
     The generation is raised once.
  3. *Nothing in the viewer*: `view::follow` does the rest. The
     `reload-in-the-viewer` story has the end-to-end test.
* **Tests.** Unit and property tests in
  `crates/codeless-nav/tests/anchor.rs` (the property below is
  mandatory; `proptest` is a dev-dependency of the crate already for
  `implicit.rs`); command tests in `crates/codeless-core/tests/reload.rs`
  (shared with reload's; this story adds its cases) on temporary files:
  `session.info`, `nav.history`, `mark.get` after `doc.reload`.
* **Contract:** none. `Location`, `Anchor` and `View` are used as
  they are; no new command, event or parameter.
* **Split roles: no.** A pure function and a command; not the main
  loop, not sanitising, not layout.
* **Points:** 5, as estimated. **Model:** opus (the algorithm and its
  property).

## Acceptance criteria

- [x] Inserting lines above an anchored position, with the anchor's
      own text unchanged, re-anchors to the same text at its new
      offset (stage 1 when the surrounding bytes are unchanged, stage 2
      otherwise), and `view.top_line` moves by the same number of
      lines.
- [x] Property test (`codeless-nav`): for any text, any offset in it
      and any edit (insert, delete or replace) that leaves the 64 bytes
      around the offset and the offset's line untouched, re-anchoring
      lands on the same text as before the edit, and the result is a
      valid position in the new text.
- [x] When the anchored text has been deleted but its nearest heading
      survives, re-anchoring falls back to that heading's location
      (stage 3), with `anchor.heading_slug` set in the result.
- [x] When the anchor's snippet appears twice in the new revision,
      re-anchoring does not pick either match and falls back to the
      heading stage.
- [x] When neither the text nor a heading survives, re-anchoring
      falls back to the start of the old line number, or of the last
      line when the new text is shorter (stage 4).
- [x] After `doc.reload` of the current document with lines inserted
      above the cursor: `session.info`'s current location, every
      `nav.history` entry of that path, a mark set with `mark.set` and
      the `'` mark are on the same text as before (their `pos.line`
      moved by the inserted lines), and locations of other open
      documents are unchanged.

## Execution notes

* **Crates:** codeless-nav (`anchor.rs`; `HistoryStack` and `Marks`
  gain a way to re-anchor the entries of one path), codeless-core
  (`commands/doc.rs`: the headings and the call in `doc.reload`;
  `commands/open.rs`: `Open::reload` applies it).
* **Commands:** none new; doc.reload (applies it).
* **Depends on:** reload, markdown/milestone-1.
* **Model:** opus.
* **Points:** 5.

## As built

* `codeless-nav/src/anchor.rs`: `Heading { slug, offset }`, `Stage {
  Exact, Snippet, Heading, Line }`, `CONTEXT` (64) and `SNIPPET_MAX`
  (120); `anchor_of`, `re_anchor` and `re_anchor_location` as adjusted.
  Stage 1 compares bytes: the up to 64 bytes before the offset, and the
  up to 64 after it in each text, which must be equal (so an offset at
  the end of the old text is exact only at the end of the new one).
  Stage 2 keeps the offset's distance from the start of the snippet
  also when the offset lies outside the snippet (the line's leading or
  trailing whitespace, or an empty line below the snippet's line), but
  only when the old text between the two is found beside the
  occurrence as well; otherwise it is clamped into the snippet. Without
  that, an offset on an empty line or in indentation would land on the
  line above or on the first character. Stage 3 takes the first new
  heading with the anchor's slug. An offset that is out of range or
  inside a character is first moved back to a boundary.
* `HistoryStack::map_path` and `Marks::map_path` (locals, globals and
  `'`) replace the locations of one path.
* `Open::reload(document, old_headings, new_headings)` re-anchors every
  history entry and mark of the path, and the current location when it
  is in that document (raising the generation once). `doc.reload`
  builds the headings: `codeless_markdown::outline` for a markdown
  revision; for the old revision of a `source` document the
  definitions its highlighting job extracted, named as `doc.outline`
  names them (`definitions_as_headings`), none while the job has not
  run and none for the new revision. Asking does not start a job. So
  for code stage 3 never hits; the slug only shows in the anchor.
* The re-anchored location carries the anchor it was found by
  (`session.info`, `nav.history`, `mark.get`).
* The command's description and `docs/configuration.md` ("Files that
  change") say how a place is found again. No contract changed.
* Tests: `crates/codeless-nav/tests/anchor.rs` (14 unit tests and the
  property `an_edit_away_from_the_offset_and_its_line_lands_on_the_same_text`,
  whose generator builds the text around a line holding the one `Z`, so
  its snippet is unique, between two padding lines of at least 64
  bytes, and edits only outside them; no `prop_assume!`; run with 20 000
  cases), and four tests added to `crates/codeless-core/tests/reload.rs`.
  The given test
  `the_current_document_keeps_its_line_across_a_reload_and_the_last_line_when_shorter`
  passes unchanged (an unchanged file is stage 1; `short` is stage 4).

Verified by the orchestrator (2026-10-15): red check, full tests,
`PROPTEST_CASES=3000` on `tests/anchor.rs`, stress 10 of 10. Mutants:
90, 13 missed when only the mutated crate's tests ran; against
codeless-nav's and codeless-core's tests, 9. Four in `by_snippet` are
caught by two edge tests; four are equivalent (`offset == start` and
`offset == end` give the same place on either branch, and `exact`'s
boundary check, since equal bytes around a boundary of the old text
make a boundary of the new). The ninth showed that `Open::reload`
checked `current` beside the location's path, which `Open` always
keeps equal: the redundant check is removed.

