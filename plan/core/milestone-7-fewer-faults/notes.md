# Notes of core 7

A draft for one-place-decided, made by reading only (2026-12-31). Nothing of it is decided.

## Draft: One place for the reader: inventory, rules, designs, trial

Prepares the story one-place-decided (`plan/core/milestone-7-fewer-faults/one-place-decided.md`).
Written 2026-12-31 on `main` at `cb8ecee37`.

**How sure this is.** Everything here is from reading code, tests and stories. No program was run and no
test. "Suspected" marks what I have not found in the code. Points are estimates. Line numbers are of today.
Paths without a crate are in `crates/pathlamp-tui/src/`; `open.rs` is `crates/pathlamp-core/src/commands/open.rs`.

## In short

* A good kind of place exists already: `HeldPlace` (`held.rs:175`), the text the cursor is on plus its row on
  the screen. The faults come from what is round it: about ten holders each carry a place along in their own
  way, "has the reader moved?" is answered by comparing row numbers, and one reload is worked out several
  times, by the core and by the view, from different inputs.
* **Recommended, design A:** the session goes on owning *the current location* in the text; the view owns
  *one* `Place` in the text and works out rows from it; **the core does each comparison of two texts once and
  the view asks it** where its places went. No change of a contract, no new command.
* It should close prompt-over-several-reloads, back-to-the-row-in-a-changed-file, lower-screen-keeps-cursor
  and the first half of switch-keeps-the-screen. It does **not** help places in files closed and opened again,
  a poor match between two texts, or the cost of counting rows from the top.
* It is more than the two stories' 16 points: **about 40, in seven steps**, with a sensible stop after step 3.
* split-the-view: its session part goes first (step 1 here), the rest after.

---

## 1. Inventory

Units: *text* = byte offset or line and column of the source; *row* = a line of the layout, true only in the
layout it was counted in; *screen row* = rows from the top of the screen.

### 1.1 The core (pathlamp-model, pathlamp-nav, pathlamp-core)

| What | Unit | Written by | Read by | Over a reload |
|---|---|---|---|---|
| `Open.location` (`open.rs:189`) | text; its `view` has `top_line` (text), `hscroll` (columns), `top_row`/`cursor_row` (rows, hints, P107) | `move_to`, `re_place`, `update` (`nav.update`), `make_current` | all commands on "here"; the view's `follow` | `ReAnchor::location` with headings. `pos` and `top_line` are moved; **the two row numbers stay as they were** |
| `Open.brought_from` (192) | text | a filter or a hidden entry of a directory | `show_kept` (1074) | ends at the next real move |
| `generation`, `moved` | counters, not places | every move; `moved` not for a reload | `follow`: jump or reload? | - |
| `HistoryStack.entries`, `index`, `held` (`crates/pathlamp-nav/src/lib.rs:103`) | text + the same hints; `held` is the number of the one entry a prompt holds | jumps; `hold` | `nav.back`, `nav.jump`, history pane | `map_path`, the same `ReAnchor` |
| `Marks` local, global, previous (`marks.rs:19`) | as above | `mark.set`, jumps | `mark.jump` | `map_path` |
| `LiveSearch.start`, `kept`, `entry` (`open.rs:286`) | text; `entry` a path | `search.start` | search, `search.abort` | the same `ReAnchor` (571) |
| `SearchTrail.led_to`, `led_end` (`open/searching.rs:49`) | text | an accepted search | opened blocks, match shown | `ReAnchor::character` |
| `DirView.filter.before` (107) | path + line | filter begins | filter ends | by the entry |
| `CursorMemory` (`directory.rs:232`) | entry name | `dir.enter` | `dir.parent` | by name |
| `Anchor` in a `Location` | text | each reload, anew | **nothing but `nav.history`'s answer** | made anew |

A resize, an option and a late drawing do not touch the core: it has no rows. A list that is filled or made
again is brought along by entry (`refill`, `replace_directory`); a derived document by line
(`replace_derived`, 437). A file closed and opened again is only clamped (`bring_within`, `place_in`): **there
is no old text to compare with.**

### 1.2 The view: where it stands now

`DocView` (`view.rs:298`) exists twice, for the document area and the directory pane.

| Field | Unit | Role |
|---|---|---|
| `base`, `top`, `cursor` (529, 422, 429) | rows | **the truth today**; `base` is the window's first row |
| `hscroll` (426) | columns | the scroll now |
| `column` (432) | text | the column cursor; `None` with the mode off |
| `placed` (438) | row + text | which text of its row the cursor was put at |
| `record_line` (315) | record + line | the cursor in the record view |
| `held` (358) | `Anchor` (rows) + `HeldPlace` (text + screen row) | the place kept over layouts, valid **while the rows equal the anchor** |
| `typed` (361) | anchor (rows) + text | the match being typed |
| `switched` (456), `other.left` (`written.rs:53`) | rows + shape | the screen before `=` |
| `selection`, `press` | text + cell | the free end follows the cursor |
| `ViewState.reported` (1577) | text line, rows, hscroll | what the session was last told; `rows_untold` (`place.rs:90`) puts a false row in it so that it differs |
| `ViewState.session_line` (1581) | text line | the session's line when it is not that of the row (blank, divider) |
| `ViewState.shown` | generation | what has been followed |

`place`, `settle`, `reveal_at` and their like are called from some 70 places in 17 files (a grep, about), so no
single place knows who moved the view.

### 1.3 The view: places to come back to

| Holder | Holds | Finds its history entry by | Over a reload | Over a new layout |
|---|---|---|---|---|
| Prompt: `prompt/origin.rs` `Origin` | `Location` as JSON, the opening text, a search `Origin`, record | the core's held entry | **one `ReAnchor` from the opening text to the last** (152) | `show_place_of` |
| Search: `search_mode.rs:87` `Origin`, `Took`, `Kept` | `HeldPlace`, line, offset, revision, **row, top**, shape | number + `renumber` (217) | `over_reload` (376) and `took_over_reload` (478), each with a `ReAnchor` of its own, reload by reload | rows counted again (`origin_drawn`, `opened.rs`) |
| Pane or help: `away.rs:47` `Left` | `Location` as JSON, `Position` (rows), `HeldPlace` + old text | **content**, `renumber` (131) | `show_reloaded` from the kept text | `show_again` |
| `Screens` (`place.rs:143`) | up to 1,000 screens as rows + shape + height | path **and the numbers told** | lost: the numbers no longer match, falls to `show_hinted` | `show_left` finds the text |
| `=`: `written.rs` `Left`, `Before` | rows + shape + `HeldPlace` | - | lost (`stands_switched`) | shape compared |
| Blocks a search opened: `opened.rs` | block ids, `Stood` (row + place) | - | `ReAnchor` of its own (177) | rows counted again |
| Mouse `Clicked.place` | `Position` (rows) | `nav.jump` | not brought | not brought |
| History pane `before`; `indexing` `Asked.at` | entry number; path + line | - | compared only | - |

Not places, though their names sound so: `repeats.rs` `held` (keys), `tokens::Held` (colours). The outline's
selection is worked out from the place.

### 1.4 What brings the place over, today

* **Reload.** Core: one `ReAnchor`, *with* headings (`open.rs:545`). View: up to six more, *without* headings
  (`search_mode.rs:414`, `:501`; `prompt/origin.rs:152`; `view.rs:1314`, `:2985`; `opened.rs:187`). So the
  two can answer differently, and the same two texts are compared again.
* **Resize.** A new width: `places_to_keep` and `show_again`. Only a new height: the place is not used, and
  `settle` pulls the *cursor* onto the screen (`ViewState::attach`, 1845).
* **Options, panes, drawings that come late.** Mostly `lay_out_in_place`; `reweave`, `set_document_format`
  and `set_document_written` have ways of their own.
* **Everything at once.** `follow` (`view.rs:2473` to 3089, 617 lines) decides by some twenty local variables
  whether this was a jump, a reload, a way back, a search or a new layout, or several of them.

---

## 2. The rules that hold today

Each must survive, or be asked about in part 5.

**Who owns what** (`docs/architecture.md`, "Positions", from line 316)
1. The session holds one current location, in the text (P1: the session holds it; P22: one per session). A
   client reports with `nav.update`, which is no jump and does not raise the generation.
2. The top is told as a source line (P2). `top_row` and `cursor_row` are hints that hold in a layout of the same
   size and text; else `pos` decides the line (P107: rows added to the history's places).
3. `view.info`'s `top` counts rows of the whole layout (P59). So rows from the top must be measured.

**What the reader is promised** (`docs/configuration.md`, 897-911 and 1255-1301)
4. A new layout keeps the cursor on its text and its screen row; setting the option back gives the same screen
   unless the reader has moved. No drift over many layouts.
5. A reload finds the place by offset, by the line's text, by heading, by line number, in that order, and says
   which. In the cursor mode the screen does not scroll if the place found is on it.
6. A search typed goes on in the new text. The same match, still on the screen: nothing moves.
7. Escape gives back the place the prompt or search began at, found again. After a wheel scroll too.
8. Closing the directory pane or the help comes back to the row left, also after a resize or a reload.

**From stories and tests**
9. A jump beats a reload in the same turn: it shows as the jump alone (reload-place-regressions).
10. A view motion made before the view has seen the reload is kept, in the old text's terms.
11. Back on the same size gives the same screen; on another size the same text (back-keeps-cursor-entry).
12. A jump ends the cursor mode, a search does not.
13. With the mode off the session may be at a match further along the line than the row's start; it stays there
    while the cursor's line is the same, so `n` goes on from the match (resize-keeps-match).
14. The wheel leaves a selection *and its cursor* alone; the cursor may be off the screen (P133, the 0.3 story
    wheel-leaves-a-selection, not built yet).
15. Escape stays where it is when the file was closed meanwhile (P106).
16. A lower screen takes the cursor along to its last row. Pinned by
    `fewer_rows_keep_the_cursor_on_the_screen` (`window_tests/mutants.rs:301`) and leaned on by two tests in
    `tests/reload_while_typing_cases.rs` (170, 194). **vim does otherwise.**

---

## 3. Three designs

### A. The view has one `Place`; the core answers where a text went (recommended)

**Two owners, two things, one link.** The session owns the *current location* (as today). The view owns *how
it is shown*. The view's place names the text; the session's offset is one field of it, no longer a second
truth kept in step by hand.

```
Place                      // text only; the one kind, for now and for later
  edition                  // the text its offsets are of
  cursor: offset           // the text the cursor is on
  on: Character | RowStart | Blank(line, rows) | Drawing(block, row) | Record(line)
  top: offset              // the text at the top left of the screen
  screen_row: signed       // the cursor's, from the top; outside the screen is allowed (P133)
  session: offset          // what the session has, e.g. a match further along
  hscroll
  exact: Option<{shape, height, top, cursor}>   // the very screen, used only if all is as it was
```

Four rules:

1. **Rows are a cache.** `top` and `cursor` become private to one module with two doors: `moved_to(..)`, for the
   reader and commands, which makes a new `Place`; and `show(&Place)`, for a layout, which does not. "Has the
   reader moved?" is then a counter raised by the first door, not a comparison of rows.
2. **One `show`** for resize, options, panes, drawings, Back, Escape: `exact` if it fits, else hold the
   cursor's text on its screen row; if the cursor was off the screen, hold the top's text.
3. **One comparison per reload, in the core.** The core keeps each reload as a *step* (old text, new text,
   compared lines, headings) until the view has taken it. The view hands over all its offsets at once: a hidden
   function, say `Session::bring_along(edition, &[offset]) -> (edition, Vec<Found>)`, like
   `Session::moved_generation` today; not a command. Several reloads are taken step by step, so every holder
   gets the answer the current place gets.
4. **One list of places kept**, each with its owner (prompt, search, pane, `=`, history entry). A history entry
   gets a number that is never used again, inside pathlamp-nav; the prompt, `away.rs` and `Screens` use it
   instead of an index, a content search or path-and-numbers.

*Hard rules.* The core sees offsets and texts, no rows. Nothing blocks: the comparison is the one the core
makes already, and there are fewer of them. The crates' dependencies stay (`pathlamp-nav` pure).

*Removes.* `Anchor`, `reported` with `rows_untold`, `session_line`, `Typed::moved`; the view's six `ReAnchor`s;
`renumber` in `away.rs` and `search_mode.rs`; the old texts in the prompt's and `away`'s origins; `Origin.row`
and `.top`; the separate ways of `reweave`, `set_document_format` and `set_document_written`.
`Screens` becomes entries of the list.

*Costs.* About 40 points. The most delicate: a view that waits for a search (`search_mode::waits`) still draws
the old text after the core has the new one, so steps must be kept and a motion made meanwhile must be brought
along (rule 10). Keep at most some eight steps, then join the oldest into one comparison. Up to 1,000 kept
screens with two offsets each make up to 2,000 more places to find per reload; `full_history_budget.rs`
measures 1,000 history places, so **measure this first**.

*For a script or a reader.* Contracts: none changed. `nav.history` shows `top_row`/`cursor_row` as today. For
readers: only what part 5 asks.

### B. The session owns every place

`View` in a location gets `top_offset` and `cursor_offset`; the core keeps the origins of prompts, panes and
searches as held entries and brings all along itself. The view keeps nothing but rows.

*Removes* more than A: also the link between the session's place and the view's. A later client (web) gets it
for nothing, and resume (tui 13, "Resume where I was") could write it to disk as it is.
*Costs.* Contract changes in the document model, `nav.update`, `nav.history` and `docs/architecture.md`. The
core must learn of things only a terminal has: a blank row, a row of a drawing, a line of a record, the exact
screen. Either it carries them as an opaque value (a second place inside the first) or loses rules 4 and 11.
Every small scroll must be reported before the next command, or the core's copy is old: that is `reported`
again. My estimate is 45 to 55 points, with fewer good places to stop.

### C. Mend the seams only

Keep all holders. Add the shared comparison (A's rule 3) and a "moved" counter in place of `Anchor` equality.
*Removes* the double answers and the double cost. *Costs* about 13 points. *Leaves* the holders, the content
search, `reported` and `session_line`, and `follow` as it is. It mends what is known and not the reason why new
ones come.

### Why A

C is, nearly, A's first steps, so A can stop there if time is short. B's extra gain is mainly for a client that
does not exist yet, and nothing in A stands in its way: the offsets `top` and `cursor` are what B would send.

### Steps for A

The suite is green after each. Tests first; the walk of one-walk-through-the-viewer (random keys, reloads and
resizes with fixed checks) must exist before step 3. "Twin" = random sequences beside the build before.

| # | Step | Points | Done when |
|---|---|---|---|
| 1 | `follow`, reporting and what they alone use move from `view.rs` to a module of their own. No behaviour | 3 | suite unedited, twin equal |
| 2 | Core: steps of a reload and `bring_along`; entry numbers in pathlamp-nav. First user: the prompt's origin | 5 | **prompt-over-several-reloads** closed |
| 3 | The view's other five comparisons use it; no `ReAnchor` left in pathlamp-tui | 5 | a grep; budget tests; helps long-line-reload-cost |
| 4 | `Place` and the two doors; `Anchor` gone; resize, options, panes and drawings through one `show` | 8 | fields private; twin equal |
| 5 | `follow` first says *what happened* (jump, reload, way back, search, search given back), then one table acts. `reported`, `rows_untold`, `session_line` gone | 8 | the walk's first check, a long run |
| 6 | Pane, help, search, history and `=` keep a `Place` in the list; `renumber` and `Screens`' key gone | 8 | **back-to-the-row-in-a-changed-file**, first half of **switch-keeps-the-screen** |
| 7 | The changes a reader sees that are said yes to: lower screen; record view under a prompt | 3 | **lower-screen-keeps-cursor**, part 1 of **prompt-over-a-record** |

Total 40. Of these, 3 come out of split-the-view, and five open stories of 11 points are closed or partly
closed by it. In the plan's terms view-works-out-its-rows becomes steps 2 to 5 and every-place-is-that-place 6 and 7.
Steps 2, 4, 5 and 6 are risky (main loop, source mapping): split roles. **Stop points:** after 3 (that is C
without the counter) and after 5.

---

## 4. The trial on paper

### Five mended faults: would A have prevented them?

| Fault | Its cause | With A |
|---|---|---|
| **typed-place-after-resize** (a resize, then a reload, scrolled the search) | `Typed::moved` was set only when a row number changed | **Partly.** The flag's fault cannot happen: a layout never counts as a motion. The other half was the core finding a wrong spot in a changed long line. A makes view and session wrong *together*, not right |
| **history-corners-review** (Escape went to an older entry; marks past the end) | an entry looked up by content; no clamping | **One of three.** Entry numbers prevent the first. Leftover anchors and unclamped marks are in files with no old text: no help |
| **pane-close-place** (closing the pane went to the line's first row) | the return was taken for a jump to the session's offset | **Yes.** The way back is an entry number with a `Place`. The case it left, a full history with a search inside the help, should go too (suspected) |
| **reload-place-regressions** (a jump after a reload was hidden; a long last line took 1.45 s) | a jump taken for a reload; rows measured too far | **Mostly no.** The core's `moved` counter mended the first and stays; step 5 only makes it one named case. The second is the cost of rows: A could bring it back, so its budget test stays |
| **back-keeps-cursor-entry** (Back put the cursor on another line) | the entry held a top *line* only | **Yes.** `top` is an offset, so a cut line at the top comes back cut. P107's hints would still be wanted for scripts |

So: two prevented, two in part, one mostly not. That is a fair guess for the 70 too, but I have not sorted them.

### The open ones

* **prompt-over-several-reloads** (after 2 or 3 reloads Escape differs from no prompt in 16 and 31 of some 450
  rounds). Cause read in `prompt/origin.rs:152`: one comparison from first text to last. With A the prompt's
  place takes the same steps as the view's. **Closed by step 2.** For `/`, where only the top row differs by 1 to 5
  rows, I suspect the kept `top` row and not the comparison; that may need step 6. Note what "right" means: a text
  removed and then put back would be found by today's single comparison and not step by step. The story asks for
  "as without a prompt", so A follows it.
* **back-to-the-row-in-a-changed-file** (Back lands on the match, not the row left). Cause read in
  `place.rs:308`: `show_hinted` drops `cursor_row` when the session is inside its line. With A the entry's place has
  `cursor` and `session` apart, both brought over: the row left is shown and `n` goes on from the match.
  **Closed by step 6.** Not if the file was *closed* in between: then the hints and the clamp, as today.
* **lower-screen-keeps-cursor.** Not a disagreement but a rule (rule 16). A makes it one line in `show`, for both
  modes and while typing. **Closed by step 7, if Andreas agrees**; the pinned test changes.
* Also looked at: **switch-keeps-the-screen**: `=`, a reload of the same text, `=` is mended (a reload is no
  motion); JSON gets it as `set_document_format` uses the same list, but its random test may find more.
  **prompt-over-a-record**: part 1 yes, since the record's line is in the place; part 2 (a blank at a wrapped row's
  end) probably; its older case (a script's motion and a reload that changes the line) yes, by step 2.

### Where A does not help

1. **How well a text is found again.** All rules of `anchor.rs` stay as they are.
2. **Files closed and opened again**, and stdin or generated documents made anew.
3. **Time.** Rows are still measured from the top (P59). long-line-reload-cost gets fewer comparisons, not a cheap one.
4. **Text that has no row of its own:** hidden marks, blank rows, dividers, rows of a drawing. `on` names them, but
   each kind still needs its rule, and new faults will come there.
5. **The order of things in a turn** (`catch_up` in `front_end.rs`). Step 5 makes it readable, not simpler.
6. **It will bring faults of its own.** `held`, `place`, `away` and `search_mode` had 125 commits in two weeks; many
   corners are held only by a test. Hence the twin runs.

---

## 5. Questions for Andreas

None of them stops steps 1 to 5. Questions 2 and 3 are needed for step 6, question 1 for step 7.

1. **The terminal is made lower and the cursor's row falls off the bottom. What moves?** Today the cursor is moved
   up to the last row, so the reader loses the place and `n` may start elsewhere. vim, as I know it (not tried
   here), scrolls the text and keeps the cursor on its word. `less` has no cursor. Story: lower-screen-keeps-cursor
   in `plan/release/milestone-6-left-from-0-3/`. *Default: as vim.* A cursor that the wheel has already left off
   the screen (P133, the wheel leaves a selection alone) does not pull the text back.
2. **Back after a search: where is "here"?** You searched, the match is on row 1 of a long wrapped line, you moved to
   row 4 and followed a link. Back should show row 4 with the cursor on it, while `n` still goes on from the match on row 1.
   Without a change of the file this is so today; the question is only to hold it as the rule also when the file has
   changed. Story: back-to-the-row-in-a-changed-file, same folder. *Default: yes.*
3. **`=` twice in JSON and XML.** In markdown two presses give back the very screen if you have not moved; in JSON
   they find the line, not the screen. *Default: the same as markdown* (the second half of switch-keeps-the-screen,
   same folder).
4. **More points than planned.** The plan has 16 for the two stories; I estimate 40, and core 7 goes from 47 to
   about 71. The viewer stories of 0.4 (tui 10 and tui 13) wait for it. Choices: all seven steps first; or steps 1 to 5 first
   and 6 and 7 beside tui 10; or only 1 to 3 (13 points: one shared comparison, one fault closed) and see
   whether faults go on coming. *Default: 1 to 5 first, then 6 and 7 before tui 13*, whose "Resume where I was" needs
   a place that can be saved.
5. **Should a script see the exact place?** `nav.history` tells a top line and two row numbers that are wrong after a
   reload. An offset for the top would be right always, but it is a change of the command API. *Default: not now*; decide it
   with "Resume where I was", which needs it on disk.

### split-the-view: before or after?

**Split it.** The story split-the-view (`plan/core/milestone-6-upkeep/split-the-view.md`, 5 points) has three parts:

* *session sync* out of `view.rs`: **before**, as step 1. `follow` is 617 lines in a file of 3,926; steps 4 and 5
  rewrite it, and a review cannot see that inside `view.rs`. It is a move, so the twin runs prove it.
* *applying the configuration* (`config.reload` lays out once, not five times): **after step 4**, when all new layouts
  go through one door. Before it, the work would be done twice.
* *rendering*: any time after step 5; it does not touch the place.

What is left of split-the-view is then about 3 points.

## Before step 2 starts

* wheel-leaves-a-selection (0.3) is merged: it lets the cursor leave the screen, and `Place` must allow it.
* one-walk-through-the-viewer exists. If its first check allows no difference inside a line, rule 13 (the match
  further along) will fail it wrongly: say so in that story.
* Measure `bring_along` for 2,000 places in the texts of `full_history_budget.rs`.
* On the throw-away branch, try the waiting view first (`search_mode::waits`): a reload, a motion, a second reload
  while the match is not known. If the design breaks, it breaks there.
