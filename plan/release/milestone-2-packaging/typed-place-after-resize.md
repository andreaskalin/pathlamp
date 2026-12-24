# A resize that moves nothing, then a reload, does not scroll the search

As a reader in the cursor mode
I want the screen to stay when the match I typed is on it
so that a file that changes does not move what I read.

## Refinement

* **Found 2026-12-21** by the second review of reload-while-typing: 18 of
  2112 resize cases. 80x24, a file with long lines, cursor 45:75 after a
  scroll of -3, `/gamma d`, a resize to 100x24, a reload that changes a line
  on the screen: line 45, top row 58 becomes line 42, top row 35. The cursor
  goes to the match either way when Enter is pressed. Not on `main` before
  that story.
* Likely cause, from the code: `Typed::moved` is set only when the row number
  of the top or of the cursor changes, so the line is typed once more after
  a taller screen or a new width that leaves those numbers alone.
* Seen once in the same runs, one-line JSON after several reloads: Escape
  leaves the view at 2:2596 and the session at 2:121. Look at it here.

## Acceptance criteria

- [x] After any resize while a search is typed, a reload leaves the screen
      where it is when the match is the same and on the screen.
- [x] The view and the session are at the same place after Escape in the
      JSON case, or the story says why not.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 4 (2 before the place in a changed long line). **Model:** sonnet (writer), opus (implementer).

## Test writer's notes

Tests: `typed_place_after_resize.rs` (7, all red on b21dfd69) and
`typed_place_after_resize_guards.rs` (8, green), in
`crates/pathlamp-tui/tests/`. No existing test was changed.

* The fault is still there. It shows after a lower screen (cursor mode on
  and off) and after a much taller one: a reload that changes a line between
  the search's start and its match moves the screen or the cursor, although
  the match was on it. On the story's screen 80x20, and 80x12 and back, move
  the column from 75 to 43. Wider, narrower and taller there do not fail.
* The story's own numbers (line 42, top row 35) come from another thing: a
  reload that changes line 42, then one that changes line 45. The line the
  search began on is then changed, its start goes to the line's first
  character, and `gamma d` is found on line 42: another match. It happens
  without any resize, so it is not pinned.
* Without a resize, the same reload moves the column from 75 to 43 too (the
  line typed once more, "as built" in reload-while-typing). Not pinned
  either way. After a resize and back the criterion asks for the screen
  typing left.
* The JSON case is there: view 2:1465, session 2:121, after a reload that
  changes the one line and adds an empty one above. **It is the same with no
  search prompt at all** (the same reload of the same viewer), so the search
  is not the cause. The test asks for one place after Escape, as the
  criterion does; the story may instead say why not, and then the
  orchestrator takes that test out.

## Settled by the orchestrator (2026-12-24)

* One rule, resized or not: after a reload that leaves the match typed the
  same and on the screen, nothing moves, the column cursor included. If a test
  of reload-while-typing pins the column of a line typed again, say so.
* The JSON case needs no search: a reload of one-line JSON in the cursor mode
  leaves the view and the session apart, so `g d` looks up another word. It is
  corrected here, search or not.

## Implementer's notes (2026-12-24)

* **Cause:** as supposed, and also without a resize: after any change between
  the start of the search and its match the line was typed once more, unless a
  row number had moved (`Typed::moved`).
* **Now** (`over_reload` in `search_mode.rs`): a match that was on the screen
  and is found again at the same text holds the place. If the reload takes it
  off the screen, the line is typed once more. `Typed::moved` is still needed
  for a view that a new layout moved when there is no match, or another one.
  A reload that shows the text formatted, or no longer, also types it again.
* **The JSON case** had two causes. The view left the cursor on the edge of the
  screen (reload-character-above-top), and the session found a place no further
  in than the line's first 120 bytes. Both are corrected, search or not.
* **A place in a changed line** (`crates/pathlamp-nav/src/anchor.rs`, module
  comment). The same line, changed, is the line found by its snippet, or the
  one with the same number when the two have enough in common and its text is
  not one the old file had. What is enough, and what happens between several
  changes, was changed after the review: see the last section.
* The exact stage no longer takes the same bytes at the same offset when a
  change before them in the line has moved them. The common parts of a line are
  measured once for all places in it: 1000 places in a line of 8 MB, 0.1 s.
* `stage` says `text` for such a place, which was `heading` or `line` when the
  line's start had changed. `docs/configuration.md` and the description of
  `doc.reload` say so.
* **The screen goes with the character** (`show_reloaded`) when the reload
  found it: rows added before it in its own line leave it on its row of the
  screen. With the cursor mode
  off the same holds for the text the cursor is on while a search is typed.
* **Comparison with `main`**, 9 765 random runs, 31 056 reloads: no difference
  that the stories do not ask for was found. In the cursor mode without a
  prompt the cursor was off its character after 1 569 of 15 222 reloads on
  `main`, after 5 of 18 251 here (more runs fitted in the time); view and
  session apart after 1 510 and 18. Against a viewer that had the new text
  first (9 408 rounds) Escape differed 156 times on `main`, never here.
* **Left, older:** a column cursor on the first character of a Markdown heading
  goes to its hidden `##` at a reload, also of the same text; on markup or a
  space that is not drawn the view and the session can be a few characters
  apart. A record put first in one-line JSON leaves a cursor in the first bytes
  of the line where it was, as the start of the two lines is the same.
* **Left:** with the cursor mode off and no prompt, a reload that adds rows
  before the cursor in its own line keeps the row number, not the text.
* Tests of this step: `typed_place_no_resize.rs`, `reload_rows_in_line.rs`,
  and `part_changed_line.rs` in pathlamp-nav.
* The rule stands where the line the search began on has changed: three cases
  of `a_search_goes_on_from_where_its_changed_line_is_found`
  (reload-while-typing) now expect the cursor where it was. The orchestrator
  changed them.
* **A place in a changed long line:** `re_anchor` in `crates/pathlamp-nav`
  found it no further in than the first 120 bytes, so in one-line JSON the
  session went to column 121. Now it is found by what the line has in common
  with the old one. For every user of `re_anchor`: marks, the history, `n`.

## Review before the merge (2026-12-24): to correct, red tests first

1. **Several changes in one line** (serious, one-line JSON): a place between
   the first and the last change goes to the first one, and the screen with it.
   60x14, cursor mode, `{"rows":[{"id":1,"w":"word1"},...150 records]}`, cursor
   on `word40`, a reload with `word10` -> `word10xx` and `word60` -> `word60yy`:
   `main` keeps the screen (top row 149), the branch goes to 29, record 10,
   and says `text`. With a time at the start of the file changed too, the
   session and the marks go to offset 11 where `main` found the record's key by
   its heading. With `/word41` typed in the raw view the screen moves from top
   row 4 to 15. Direction: between the common start and end, look first for the
   text around the place (the `CONTEXT` bytes) within the changed part, the
   nearest to where it would be; else the heading; else do not move the screen.
   A single change was right in 676 of 676 cases.
2. **Another record that looks alike** is taken for the line, changed, and
   `stage` says `text` where `main` said `line`: a rotated JSON Lines log whose
   records share their keys (162 of 556), `- [x] call Bob` replaced by
   `- [x] eat`, `let a = foo();` by `let b = bar();`. The place is on the same
   line as on `main`; what is lost is the honest answer.
3. **The screen scrolls although the new place is on it**, when the place was
   lost (stage `line`, or inside a change): the screen goes with the character
   only when the character was found.

Right or better than `main`: other line edits, the cursor mode off, selections,
CSV, cost.

## Test writer's notes, after the review (2026-12-24)

17 red tests, 4 guards (green). No existing test was changed; in
pathlamp-nav and pathlamp-tui only the 17 fail.

* Finding 1, red: `several_changes_in_line.rs` in pathlamp-nav (6, one a
  property) and `reload_several_changes.rs` in pathlamp-tui (4). The
  review's numbers show: top row 4 to 15 for the typed search, the session
  and a mark at offset 11.
* Finding 2, red: `look_alike_line.rs` in pathlamp-nav (3) and
  `reload_look_alike.rs` in pathlamp-tui (1). Guard:
  `look_alike_line_guards.rs` (3).
* Finding 3, red: `reload_lost_place.rs` (3); guard:
  `reload_lost_place_guards.rs` (1). Both in pathlamp-tui.
* Findings 1 and 2 pull against each other. The JSON with the changed time
  keeps about 60 % of the line, `- [x] call Bob` and `- [x] eat` 67 %, so a
  higher share of the line alone cannot tell them apart. The length of the
  common parts can (`CONTEXT` bytes or more in the JSON).
* A place inside one single change still goes to the start of the change
  (`part_changed_line.rs`, no headings there). With a heading, "else the
  heading" would send it there instead: not pinned either way.
* Not pinned: a line changed near both its ends (a time first, a count
  last) has little in common from either end and is not taken for the same
  line, so a place between goes to the start of the line, stage `line`.

## Settled by the orchestrator after the review (2026-12-24)

* A place inside a change goes to the start of that change, whether the line
  changed in one part or in several; the heading is used only when nothing
  unchanged before the place can be found in the line. For one-line JSON the
  heading can be the top of the file.
* A line changed near both its ends (a time first, a total last) is the same
  line when the text around the place is in it: pinned.
* Which rule tells a changed line from another one that looks alike is the
  implementer's, within the tests; a wrong `text` for `line` costs less than a
  place lost.

## Implementer's notes, after the review (2026-12-24)

* **Several changes in a line** (`runs.rs` in pathlamp-nav, new). Between the
  common start and end the two lines are aligned once, for all places in
  them: first the blocks of 64 bytes that each text has once, wherever they
  are now, then what is left between them, from one difference to the nearest
  16 bytes that agree again. A place in such a run moves with it; one in a
  change goes to the end of the run before it. Aligned, and not searched for
  place by place, because in records that look alike the nearest occurrence
  after a record was removed is the next record's.
* A change at the very start of a line has nothing before it: its start is
  the line's, not the heading. So the heading is used only when the line
  itself is not found.
* **The same line or one that looks alike.** What the new line has in common
  with the lines beside the old one does not count. Of the rest of the
  shorter line at least half, or 64 bytes, must be the old line's.
* **The screen** (`show_reloaded` in `held.rs`): `ReAnchor::character` says
  whether the character was found. The viewer asks it only when the cursor
  has come to another row or line than the one counted. A lost place on the
  screen does not scroll it, also when that is a heading
  (`reload_lost_to_heading.rs`), and Escape follows the same rule for the
  place the search began at.
* **Cost**, lines of 6 to 8 MB with 1000 places and several changes, repeated
  text included: 0.1 to 0.4 s in a release build, 1 to 4 s in a debug one.
* **Left:** a line that has both changed and got another number, when lines
  were added or removed above it, is found by its number, as on `main`.
* **Left:** in text that repeats itself throughout, more than 64 kB put in
  between two other changes is not passed over: a place after it goes to the
  start of the change.
* **Left:** a record moved within its line is followed only where it has a
  block of 64 bytes that occurs once.
* **Left:** unchanged text of fewer than 16 bytes between two changes is part
  of the change.

## Second review (2026-12-24): to correct, red tests first

1. **A long line whose records changed order stops the viewer** (serious): 202 kB
   of one-line JSON, 2000 records sorted another way: 3.2 s for a reload in the
   cursor mode, 14.3 s with a search typed; `main` 0.03 s. `next` in
   `crates/pathlamp-nav/src/runs.rs` hashes up to 64 kB of the new text for a gap
   of a few bytes in the old. The work for a line pair must have a bound that
   grows with the length of the line only.
2. **Escape from the `:` prompt or a finder after a reload** leaves the screen
   where it was, though the character was found: the origin the prompt keeps
   (`prompt/origin.rs`) still has the character's place in the old text.
3. **A place in a change right after a moved record** goes to where that record
   is now. It is to go to the start of the change: after the last text before it
   that is in its order in the new line.
4. **Many places on long lines that were all replaced** (300 places, lines of
   16 kB: 1.4 s; `main` 0.00 s): bounded by the same work, within a budget.

Tests: 1 `records_reordered_budget.rs`, 3 `moved_record.rs`, 4
`replaced_lines_budget.rs`, guards `moved_record_guards.rs` (pathlamp-nav); 2
`prompt_escape_after_reload.rs`, `prompt_escape_lost_character.rs`
(pathlamp-tui). For 4 a linear walk alone is not enough: a line with too little
in common need not be compared with its neighbours.

## Implementer's notes, after the second review (2026-12-24)

* **Cost and moved records** (`runs.rs`) have one answer. Of the blocks that
  each text has once, the runs that keep their order in both lines, with the
  most text, are the frame of the line. Only what is between two of them is
  walked, without the records that were moved. Those parts do not overlap, so
  the work is bounded by the length of the two lines and needs no budget of
  its own. A place in a change goes to the end of the last run before it that
  is in order; one in a moved record is still found there.
* Two lines that share no block of 64 bytes are searched 4 kB ahead for the
  next run, not 64. With too little in common the lines beside are not
  compared.
* The hash of the blocks has another base in each comparison, so a file
  cannot be made to have hashes that are slow to look up.
* **Escape from a prompt** (`prompt/origin.rs`): the character of the place is
  followed from the text the prompt was opened in to the one shown, over any
  number of reloads.
* **One comparison per reload** is not shared by the session and the viewer:
  a `ReAnchor` borrows both texts, and the session does not keep the old one.
  Within `over_reload`, `took_over_reload` and the prompt one is shared now.
* **Times**, one-line JSON sorted another way, in a release build: 15 ms for
  200 kB, 76 ms for 1 MB, 0.7 s for 8 MB (debug: 0.2, 0.9 and 7.2 s).
* **Left:** of records of about 90 bytes that were all sorted another way,
  half are found; shorter ones have no block of their own and are not.

**Verified (orchestrator, 2026-12-24):** made-with-ai-said,
typed-place-after-resize and reload-character-above-top were merged together:
full `xtask ci` passed on the combination, and `xtask red` for every red commit
of both branches (1 and 18). The two place stories had two opus reviews, whose
findings were corrected red tests first, and a re-check that found nothing to
stop the merge; what it left is in long-line-reload-cost and
prompt-over-several-reloads. The publish dry run and a trial install passed.
