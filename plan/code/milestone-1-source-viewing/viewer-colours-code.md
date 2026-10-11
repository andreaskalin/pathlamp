# The viewer colours code

As a reader of code
I want the viewer to show code in colour, in a source file and in a
markdown file's code blocks
so that reading code in codeless looks as it does in an editor.

## Refinement

* Found by the orchestrator looking at the viewer in a terminal
  (2026-10-11): the viewer colours no code at all. A fenced block in a
  markdown file is drawn in one colour; a source file is plain. Only
  `codeless render --color` paints the highlighter's tokens. Markdown 4
  built the highlighting and was demoed through `render`; no story
  made the viewer consume it. Andreas: source code matters more than
  anything else still open.
* The client starts the highlighting job for the document it shows
  (`Session::highlight`, with the view's lines as the viewport) when a
  document becomes current and when its revision changes, and again
  with a new viewport when the view has moved far from the one given
  (so the chunks around what is read come first). It keeps the token
  spans that `doc.progressed` brings, for the current document and
  revision, and paints them: each token's class from the theme over
  the cells that show its bytes, found through the position map as
  search marks are (`search_marks::paint_cells`). The search marks,
  the selection, the cursor and the focused link are painted over the
  token colours.
* The document is shown at once, uncoloured; colour arrives chunk by
  chunk and each arrival redraws only the rows it touches. Nothing
  waits for the job (no command blocks the main loop).
* Tokens are kept per document while it is in the history's reach of
  the client: coming back to a document with `nav.back` shows its
  colours without a flash of plain text if they are still held, and
  starts the job again if not. What is held is bounded (the number of
  documents, and for one document its size): say what the bound is.
* Colour depth and `NO_COLOR` follow the theme and `codeless-term` as
  everywhere else; with no colour the viewer is as it was.
* Works for code blocks of markdown now, and for source files as soon
  as `source-highlighting` makes the job cover them; the two stories
  meet in the last criterion.
* Stability: colour arriving never moves text, the cursor or the view.
* The orchestrator looks at a Rust file and a markdown file with code
  blocks in a real terminal before this is ticked.

## Acceptance criteria

- [ ] In the viewer, the cells of a fenced Rust block's keyword,
      string and comment have the theme's colours for
      `token.keyword`, `token.string` and `token.comment` once the
      job has finished; the frame, the gutter and prose do not.
- [ ] `view.render` right after opening returns at once with the code
      uncoloured, and a later render has it coloured; the text, the
      cursor and the view's top are the same in both.
- [ ] After a jump far down a long document the rows in view are
      coloured without waiting for the rows above them (the chunks
      around the new viewport arrive first).
- [ ] A search mark, a selection, the column cursor and the focused
      link show over coloured code as they do over plain text.
- [ ] `nav.back` to a document seen before shows its colours; a
      reload (a new revision) drops the old tokens and colours again.
- [ ] With `--color never` and under `NO_COLOR` no cell differs from
      what it was before this story.
- [ ] A source file with a detected language is coloured in the
      viewer (with `source-highlighting` merged); one without a
      language is shown as before.
- [ ] Property test: for any markdown document with code blocks and
      any order of chunk arrivals, the text drawn is the same as with
      no tokens at all, and every coloured cell shows a byte of some
      token of that class.

## Execution notes

* **Crates:** codeless-tui (the client's event handling, the view's
  painting); codeless-core only if `Session::highlight` needs
  nothing more than it has.
* **Commands:** none.
* **Depends on:** source-documents; markdown/milestone-4. Meets
  source-highlighting in its seventh criterion.
* **Model:** opus.
