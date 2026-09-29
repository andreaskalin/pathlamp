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
- [ ] A `sel.get` on a keyboard selection that visually spans the
      gutter column excludes the digits from the returned text.
- [ ] A code block of 120 lines shows a 3-digit-wide gutter; a block of
      9 lines shows a 1-digit-wide gutter, each read from
      `view.render`.
- [ ] `dispatch("config.toggle", {name:"view.code_line_numbers"})` a
      second time turns the gutter back off, matching
      `option-toggles`'s own round-trip guarantee.

## Execution notes

* **Crates:** codeless-core (registers the new `view.code_line_numbers`
  option), codeless-tui (gutter rendering, frozen alongside horizontal
  scroll).
* **Commands:** none new (config.toggle, used with the new
  `view.code_line_numbers` option).
* **Depends on:** tui/milestone-4 (option-toggles); horizontal-scroll;
  markdown/milestone-2 (code-frames).
* **Model:** sonnet.
