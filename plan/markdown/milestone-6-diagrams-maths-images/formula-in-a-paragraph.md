# A formula on lines of its own in a paragraph is drawn

As a reader of documents with formulas
I want a `$$…$$` right under a line of text drawn as a block is
so that a formula looks the same whether or not its author left an empty line.

## Refinement

* Split from mathematics on 2026-12-27. A `$$…$$` with no empty line between it and the text is a `math` span
  of the paragraph and not a block (formulas-in-the-model). It is common.
* Drawn: a `$$` that begins its line and ends one. The paragraph is then rows of text, the room, and rows of text.
* Not drawn here: a `$$x$$` within a sentence, a heading or a table cell. That is inline-formulas.
* A story of its own because all that is drawn until now is known by its block. `DrawnId`
  (room-for-pictures) has a place for the span; here it is used for the first time. inline-formulas needs the same.
* If 0.4 is to be shorter this is the story to leave out: the source is shown, in its colours.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`, Layout: "A `math` span on lines of its
  own may have a picture too: the paragraph's text ends above the room and begins again below it. The
  room's source is the formula's, not the paragraph's." And `search.clear` in `docs/command-signatures.md`: what a
  search shows as source is a block or such a formula.
* **Decided by the orchestrator, 2026-12-28** (the code of mathematics is there):
  * No blank row between the text and the room: the author wrote them as one paragraph, and the picture has air of its own. For Andreas's look.
  * "Begins its line and ends one" is asked of the source: only blanks and the marks of the containers (`>`, the indent of an item) stand before it, and only blanks after it. A `$$…$$` that begins its
    line and is followed by a comma or a full stop is not on lines of its own: it keeps its source, and is inline-formulas.
  * `Y` on such a formula copies the lines of the file it is on.
  * A formula within a link, emphasis or a heading keeps its source.
  * The core finds these spans by the document model and the source, in one place that layout and core share, so that none is drawn that has no room.

Traps:

* By block id today, all in the viewer: `Opened`, `is_a_drawing`, `is_drawn`, `drawing_at`, `with_drawings`
  and `drawable_at` (`drawings.rs`), and finding an opened block again after a reload (`opened.rs`). With the block's id a selection of
  one word of the paragraph would take the formula with it, and a search in the text would open it.
* `drawn_otherwise` in `window.rs` takes the block from the text of an id, by its first dot.
* The core's store finds what is to be drawn by walking blocks (`diagrams_in`): now their spans too.
* The paragraph's wrapper (`set_wrap`, `begin`, `end` in the layout's `builder.rs`) must be ended before the room and begun
  again after it, with the prefix of later lines, and with no empty row where the formula is first or last.
* `text_first` in `list.rs`: an item that begins with such a formula has it beside its marker.
* A soft break before and after the formula is a line's end here, also with `view.join_lines` on.

## Acceptance criteria

- [x] Text, formula, text in one paragraph are rows of text, the room, and rows of text; so in a list, a quote and a
      footnote; with two formulas; with the formula first and last.
- [x] A `$$…$$` that does not begin its line and end one keeps its source.
- [x] Clicking, selecting and copying the formula takes the formula with its dollar signs and not the paragraph; a selection
      that ends in the text beside it leaves it out.
- [x] A search into the formula shows that formula's source and no other's; a match in the text beside it opens none.
      `search.clear` draws it again, and a reload meanwhile opens no other.
- [x] With `view.join_lines` on and off.
- [x] Without pictures the paragraph is what it is today.
- [x] The random walks of room-for-pictures pass with such paragraphs among the blocks.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core (`draw.rs`), pathlamp-tui.
* **Depends on:** mathematics.
* **Commands:** none new.
* **Points:** 3.
* **Split roles** (P100). An opus review with random walks.
* **Model:** opus.

## As built

* `formula.rs` of pathlamp-layout is the one place that says which formulas of a paragraph are on lines of their own; the core asks it too. `paragraph.rs` lays out the text, the room and the text.
* The viewer tells the core which places are on the screen (`Session::drawings_at`), so that the formulas nearest to them are made first in a long paragraph.
* All that asked for a drawing by its block now asks by `DrawnId`: selection, search, cursor, reload.
* No blank row between the text and the room: `\frac{a}{b}` all but touches the line above it. For Andreas's look.

**Verified** 2026-12-28 by the orchestrator: each diff read; `red` proven for all 6 red commits; full `ci` with `main` in it: 13,411 passed; five rounds, pinned to one CPU, of the tests it touches in core, tui and the binary.
An opus review (35,000 odd texts, walks of the layout and the viewer against a fresh one, kitty in both themes) said "merge". Of eight wrong changes to the code five were not caught: tests were added for four, and the fifth showed a filter that was not needed, which is gone.
Its measurements with thousands of formulas are the story many-formulas-stop-nothing.
Read but not tried in the viewer: git marks, follow mode, far hits.
