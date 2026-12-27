# A picture has its room in the document

As a reader
I want a picture to stand in the text as a block does
so that I can scroll past it, select it, copy it and search in it as in a drawn diagram.

## Refinement

* Split from mathematics on 2026-12-27. The layout reserves rows for a picture of a given size in
  cells, and all commands treat it as a drawn diagram. Formulas, images and mermaid pictures use it.
* No formula is drawn yet: the tests give the sizes and the pictures.
* **Decided by the orchestrator, 2026-12-27:**
  * The cursor moves over a picture **row by row**, as over a drawn diagram, not over the block as one
    row: an image may be three quarters of the screen, and `j` in `less` moves a row.
  * **No frame, at the left**, with one blank column at each side. A `math` fence has no frame
    while it is drawn: a formula is to look like mathematics.
  * **The selection and the cursor are shown at the two edge columns only.** Both themes
    show them in reverse, and in kitty a formula in the text's colour on reversed cells was
    all but invisible, whether placed over or under the text.
* **Settled when the tests were read, 2026-12-27:** scrolled sideways, only a picture wider than the window is cut at the left, as only a line that does
  not fit moves. A click on any row of a picture puts the cursor on its first row, as on a diagram. The selection and the column cursor are in reverse at the edge
  columns; the line cursor is only bold in the dark theme, so there it is not seen on a picture, as it is not on a blank line: for Andreas's look in mathematics.
* **Contract** (the orchestrator, before the tests), `docs/architecture.md`:
  * Layout: "`LayoutOptions::drawings` has by `DrawnId` (a block, and for a formula within a paragraph the
    place of its span in the block) a drawing: `Text`, the rows of a diagram, or `Picture`, a size
    in cells and nothing else. A block with a picture is laid out as a room: as many rows as the
    picture has, with no frame and no fence, and one blank column at each side. Each such `Line` has
    `picture`: whose it is, the column the picture begins at, and which of its rows this is. The room's
    source is the whole block with its marks. Layout knows no pixels, bitmap or colour, so a picture
    that only looks different is no new layout."
  * Terminal: "A drawn formula, as a drawn diagram, is selected and copied whole as its source, and shown as
    its source while a search has it open and by `=`. The selection and the cursor are shown at the
    room's two edge columns, not under the picture, whose ink would not be seen there."
  * `docs/command-signatures.md`, `view.render`: "where a picture is, the rows are blank"; `sel.get`,
    `sel.yank` and `search.clear` say "drawing", which now is a picture too.

Traps:

* **The rows are blank.** `drawing_rows` in the viewer's `window.rs` knows a drawing by a run whose class
  begins with `diagram.`, and serves `held.rs` and `line_source.rs`: ask the line's `picture` instead.
* The blank line above a block has that block's id, so `is_drawn` in `drawings.rs` is true for it.
* `is_blank` in `motion.rs` and `markup_only` in `mouse.rs`: a run of spaces is text to them, a line
  without a run is not.
* `is_diagram` of the core is the gate in the viewer's `drawings.rs` (`drawable_at`), `opened.rs` and
  `held.rs`. A formula may pass it **only where it can be drawn**: in a terminal without
  pictures a search in a formula must be what it is today.
* `code_rooms` is filled by `code::lay_out` only. A `$$` block is laid out by `paragraph::lay_out` and
  would have no room, so nobody would draw it.
* `lay_out_item` in the layout's `list.rs` treats a formula without a fence as text beside the marker, one in a
  fence as a box. A picture is a box in both.
* `drawn_otherwise` and `set_drawings` compare drawings by content, which is right for a size. A bitmap
  must not be looked for there: another colour is no other layout.
* `DrawnId` has the span from the start: formula-in-a-paragraph and inline-formulas need it. Here
  only blocks are used.
* The mark in a room's cells (pictures-in-the-viewer) is what tells `selection::paint`, `column::paint` and
  the search marks which cells to leave alone.

## Acceptance criteria

- [ ] A `math` block, in a fence or not, with a picture of so many columns and rows has that many rows: at the top
      level, in a list, a quote, a footnote, and a quote in a list. Without one it is as today.
- [ ] Every row maps to the whole block, marks included. A click, a selection by characters and by lines, and
      `sel.yank target=line` follow the rules of mermaid-copy.
- [ ] Selected, or under the cursor, the two edge columns show it, and the cells of the picture keep their look.
- [ ] A search into it shows its source, which stays while the search goes on; `search.clear` shows the
      picture again. `=` shows it as written.
- [ ] `j` and `k` move a row at a time. Scrolled half out at the top, the first row of the screen is the right
      row of the picture; a resize there and back keeps it.
- [ ] Scrolled sideways in a document with a wide block, a picture is cut at the left.
- [ ] The random walks of `drawn_search_property.rs` and `drawn_copy_property.rs` pass with pictures among the
      diagrams.
- [ ] A picture that comes measures no other block again.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core (the gate), pathlamp-tui.
* **Depends on:** formulas-in-the-model, pictures-in-the-viewer, mermaid-source, mermaid-copy.
* **Commands:** none new.
* **Points:** 5.
* **Split roles** (P100). An opus review with random walks.
* **Model:** opus.
