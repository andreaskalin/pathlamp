# Line numbers

As a reviewer of agent-written code
I want line numbers next to source code, including inside a fenced
code block, that stay fixed when I scroll sideways
so that I can point someone at an exact line without counting, however
wide the code is.

## Refinement

* Extends `tui/milestone-4`'s `option-toggles` mechanism
  (`config.toggle name=view.line_numbers`) from source-code documents,
  where it already works, to fenced code blocks inside markdown: this
  story adds the `view.code_line_numbers` option, off by default
  since a short inline example rarely needs numbering, and wires the
  gutter into `codeless-layout`'s code-frame rendering
  (`markdown/milestone-2`'s `code-frames` story).
* The gutter is a column outside the text, drawn from the block's own
  starting line offset (not the document's line count), matching how
  most editors number a fenced block from 1, and how `codeless-layout`
  already treats line numbers as a layout option rather than part of
  the text (`docs/architecture.md`, "Document model").
* When a numbered block is in the horizontal-scroll stage
  (`horizontal-scroll`, this milestone), the gutter is part of the
  frozen region and stays in place exactly like a table's first
  column — the two features share one "fixed on the left" mechanism
  in the client, not two.
* The gutter has no source range, so it is excluded from selection and
  yank by the same position-map property `tui/milestone-5` relies on:
  dragging across a numbered code block never picks up the numbers.
  This is the concrete case the milestone 5 demo names.
* Width is the number of digits the block's highest line number needs,
  right-aligned with one space of padding.
* **Design, decided by the orchestrator (2026-10-07)** before
  dispatch, so no agent invents it:
  * The gutter is drawn by `codeless-layout`, inside the code frame,
    because only the layout knows a block's line count and where its
    frame starts. New field `LayoutOptions::code_line_numbers: bool`,
    default false, part of what makes a layout reusable (like
    `join_lines`).
  * A framed body row with numbers on: left border, space, the number
    right-aligned in `digits` columns, one space, the code, space,
    right border, where `digits` is the width of the block's highest
    code line number. The code's room shrinks by `digits + 1`; the
    frame keeps its width. The top and bottom borders are unchanged.
  * Only the first row of a code line has its number; wrapped
    continuation rows have blanks there. Numbers count the block's code
    lines from 1.
  * Gutter cells (digits and the space after them) are a run of class
    `rule` (as the source-file gutter, `codeless-tui/src/gutter.rs`)
    and map to no source offset, like the frame's borders.
  * An unframed code block (width under the frame minimum) has no
    gutter. Nothing is ever dropped.
  * One "fixed on the left" mechanism: `Layout` gains
    `code_blocks: Vec<CodeLayout>`, with `CodeLayout { block: BlockId,
    frozen_width: usize }`, one entry per numbered framed code block,
    in document order; `frozen_width` counts the cells from the start
    of the line through the gutter's trailing space, measured the same
    way as a table's `FrozenRegion::first_column_width`. The client's
    `frozen_width(line)` (`codeless-tui/src/view.rs`) consults tables
    and code blocks alike.
  * `view.code_line_numbers` is a boolean option registered in
    `codeless-config` next to `view.line_numbers`, read by the client
    the way `view.line_numbers` is and passed into `LayoutOptions`; a
    toggle relays out the document. Documented in
    `docs/configuration.md`. No new key binding in this story.
  * The `sel.get` check in the original criteria needs `sel.*`
    (tui 5); `mouse-selection` in tui 5 already checks that a selection
    over a numbered code block excludes the numbers. Here the same
    property is checked one level down, on the position map.
* Out of scope: numbering wrapped continuation lines of a single long
  code line — only the source line gets a number, matching how `less
  -N` numbers logical, not display, lines.

## Acceptance criteria

- [ ] `dispatch("config.toggle", {name:"view.code_line_numbers"})`
      followed by `view.render` on a fixture with a fenced code block
      shows a right-aligned numeric gutter starting at 1 for that
      block, and no gutter for surrounding prose.
- [ ] The gutter's numbers stay in the same screen columns while
      `view.hscroll` moves the code's content sideways, verified via
      `view.render` before and after a scroll.
- [ ] Every gutter cell of a numbered code block maps to no source
      offset, and every source offset of its code maps to a cell after
      the gutter (the `sel.get` check moved to tui 5's
      `mouse-selection`, which already has it).
- [ ] A code block of 120 lines shows a 3-digit-wide gutter; a block of
      9 lines shows a 1-digit-wide gutter, each read from
      `view.render`.
- [ ] `dispatch("config.toggle", {name:"view.code_line_numbers"})` a
      second time turns the gutter back off, matching
      `option-toggles`'s own round-trip guarantee.

## Execution notes

* **Crates:** codeless-layout (the gutter inside the frame, its
  position map, `CodeLayout`), codeless-config (registers the new
  `view.code_line_numbers` option), codeless-tui (reads the option,
  frozen alongside horizontal scroll).
* **Commands:** none new (config.toggle, used with the new
  `view.code_line_numbers` option).
* **Depends on:** tui/milestone-4 (option-toggles); horizontal-scroll;
  markdown/milestone-2 (code-frames).
* **Model:** sonnet for the red tests, opus to implement. Touches
  layout's source mapping: split roles.
