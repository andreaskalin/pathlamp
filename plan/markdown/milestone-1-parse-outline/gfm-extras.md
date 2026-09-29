# GitHub-flavoured extras

As an implementer of a later story
I want GitHub-flavoured tables, task lists, alerts, footnote
definitions and front matter turned into model blocks
so that the layout and highlighting stories have real data to
render instead of stubs.

## Refinement

* Tables are model only in this milestone: a `table(alignments)`
  block holding rows of cells, per-column alignment (left, center,
  right or none, from the colon markers in the delimiter row), and a
  natural width per column — the unwrapped display width (via
  unicode-width) of that column's widest cell. The shrink, wrap and
  scroll cascade over these natural widths is the tables milestone's
  job, not this story's.
* Task list items set the `task` field on their `item` block to
  checked or unchecked, read from `[x]`/`[ ]` in the source.
* GFM alerts (`> [!NOTE] …`, `[!WARNING]`, `[!IMPORTANT]`, `[!TIP]`,
  `[!CAUTION]`) parse into `alert(kind)` blocks. Confirm the exact
  comrak option that enables this against the pinned comrak
  version's own docs when implementing — it is not confirmed against
  the research files, so treat it as something to verify, not a
  given.
* Footnote definitions (`[^1]: text`) parse into `footnote` blocks,
  matched by id to the footnote-reference links from the `links`
  story.
* Front matter (a leading `---`-delimited YAML block) parses into a
  metadata block, excluded from the document's regular block flow.
  As with alerts, confirm the enabling comrak option at
  implementation time.
* Out of scope: rendering any of this (headings-and-spacing,
  quotes-and-alerts, table stories in milestone 2 and 3); this story
  only produces the model data.

## Acceptance criteria

- [ ] A GFM table fixture with `:--`, `:-:` and `--:` alignment
      markers parses into a table block with rows, cells and
      per-column alignment matching the source.
- [ ] A table's natural width per column equals the unicode-width of
      its widest cell, verified against a fixture with wide (CJK)
      characters.
- [ ] `- [x] done` and `- [ ] todo` parse with `task` set to checked
      and unchecked respectively.
- [ ] A `> [!NOTE] …` block parses into an `alert` block with
      `kind: "note"`.
- [ ] Front matter at the top of a file parses into a metadata block
      and does not appear in the document's regular blocks.
- [ ] `[^1]: text` parses into a `footnote` block whose id matches
      the corresponding `[^1]` reference link from the `links` story.

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-text.
* **Commands:** none.
* **Depends on:** blocks, inlines, links.
* **Model:** sonnet.
