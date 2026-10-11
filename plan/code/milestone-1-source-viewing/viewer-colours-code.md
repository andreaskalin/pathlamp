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

## As built

* `codeless-tui` only, in a new module `tokens`; no command, no
  option, nothing in `codeless-core`. Hooks outside it: a field on
  `ViewState`, `DocView::revision`, `Client::coloured`, one call in
  the paint sequence (`render_body`, before the search marks), one
  call in `FrontEnd::dispatched` (after `view::follow`), three lines
  in `Viewing::open`, and `search_marks::paint_source`, which
  `paint_cells` is now a case of (the painter is told the layout line
  and the source offset, and hands what it found to the cell).
* **How chunks reach the loop.** The client holds an in-process
  subscription to the session's `doc.*` events
  (`Bus::subscribe_in_process`: it empties the queue after every
  dispatch) and takes `doc.progressed`, `doc.finished` and
  `doc.closed` from it in `tokens::refresh`. So that a chunk is drawn
  when it arrives and not at the next key, `Viewing::open` starts one
  thread per loop (`tokens::listen`) that holds a bounded subscription
  to `doc.progressed` and posts the loop an event per chunk. The
  core's loop has no event meaning "something arrived", and its
  events are not this story's to extend: the thread posts
  `Event::JobFinished`, which collects finished jobs (none, usually)
  and has the front end catch up. **For the orchestrator:** an event
  of its own (`Woken`, say) in `codeless_core::runtime` would say
  what is meant. A loop whose client never called `Viewing::open`
  (`serve --headless`) has no such thread; it takes the chunks at its
  next dispatch and when the job finishes.
* **Painting.** A token's style (`Theme::resolve` of its class)
  replaces the colour and the attributes of the cells that show its
  bytes, with the `cursor.line` overlay kept on the cursor line; the
  marks, the selection and the column cursor are painted after, as
  before. Cells are found through the position map, so a token that
  wraps paints both rows, and frames, gutters, line numbers and prose
  are never touched. Lookup is a `BTreeMap` of chunks by offset and a
  binary search in the chunk, per cell on screen: nothing scans a
  document's tokens.
* **Redraws.** Colour arriving is a present like any other: the
  client's diff writes only the rows whose cells changed.
* **When the job is started.** For the document the area shows, when
  nothing is held for its path and revision: it became the one shown
  (and is not among those held), its revision changed, or it was
  closed and opened again. The viewport is the source lines on
  screen. It is started again, with the lines then on screen, when
  the view is 500 lines or more (`FAR_LINES`, one chunk of the job's)
  past either end of the viewport last given **and** spans are
  missing: the job is still running, was cancelled or failed, or
  chunks were dropped to the bound. A job that ran to its end with
  everything kept is never started again. Scrolling and paging near
  the viewport start nothing. Without colour (`ColorDepth::None`:
  `--color never`, `NO_COLOR`, a monochrome terminal) nothing is
  started and nothing held.
* **What is held.** The spans of the 8 documents shown most recently
  (`MAX_DOCUMENTS`; the story's "in the history's reach" is this: the
  client does not read the history), the one shown longest ago
  dropped; of one document 200 000 spans (`MAX_TOKENS`, about 5 MB),
  the chunks farthest from the viewport last given dropped first. A
  document whose job is still running when it is dropped keeps its
  job to the end; its chunks are discarded on arrival.
* **Source files (criterion 7).** Tested by publishing
  `doc.progressed` chunks for a `source` document on the session's
  bus, since the job publishes none for them on this branch's base.
  The check against the real job is for the orchestrator once
  `source-highlighting` is merged.
* **Tests.** No test waits on a thread's timing for what it asserts:
  `settle` turns the loop until `job.list` has no running job, and
  `feed` publishes a chunk on the bus and turns the loop once. The
  far-jump test asserts the order of the second job's chunks when
  the first was still running at the jump, and only that one job ran
  otherwise; the rule itself is pinned by unit tests.
* **Seen in a terminal** (tmux, 256 colours): keywords, strings,
  comments, function names and operators in different colours in a
  Rust and a Python block, frames and prose as before, the text
  identical to an uncoloured capture, the search mark reversed over
  the keyword's colour, nothing coloured under `NO_COLOR`.
* **Not done here, found on the way:** after a jump to the end of
  one very long code block the first colour takes as long as
  highlighting the block up to there (the job's state at a line
  needs the lines before it, and a job started again starts from the
  block's first line): in a debug build 5 to 10 seconds for 20 000
  lines. Keeping the highlighter's checkpoints across jobs of one
  revision would be the core's.
