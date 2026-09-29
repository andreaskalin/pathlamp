# Tables at natural width

As a reader
I want tables that fit the available width to render borderless,
aligned and styled the way markless does
so that ordinary tables look right without any special handling.

## Refinement

* Port markless's borderless table look (`render_table`,
  `render_table_row`, `render_table_inner_divider`,
  `research/markless.md` section 5), with its MIT attribution
  comment and a `THIRD-PARTY.md` entry: cells padded one space either
  side, columns separated by `│`, one `─`/`┼` divider under the
  header row only.
* This is cascade stage 1: it applies when the table's natural width
  (computed in the `gfm-extras` story, milestone 1) already fits the
  layout `width`. Stages 2 through 4 are separate stories.
* Per-column alignment (left, center, right, none) comes from the
  table block's `alignments` and controls cell padding position.
* Inline styles inside cells (emphasis, code, links) reuse the same
  `Run` machinery as paragraphs, so a bold cell renders bold.
* Under the `ascii` glyph set, `│` becomes `|` and `─`/`┼` become
  `-`/`+`.

## Acceptance criteria

- [ ] A table whose natural width fits the layout width renders with
      one-space cell padding and `│` column separators.
- [ ] A single `─`/`┼` divider line appears under the header row
      only.
- [ ] Per-column alignment (left, center, right) matches the
      source's colon markers, verified by the padding position in
      each column.
- [ ] A cell containing inline emphasis renders the emphasised text
      as a styled run, not literal `*` characters.
- [ ] Under `ascii` glyphs the table uses `|`, `-` and `+` only.

## Execution notes

* **Crates:** codeless-layout.
* **Commands:** none.
* **Depends on:** markdown/milestone-1, markdown/milestone-2.
* **Model:** sonnet.
