# Markdown can be seen as it is written

As a reader of markdown
I want one key that shows the file as it is written, and back
so that I can see where a link goes, how a table is typed, and the source of a diagram or a formula.

## Refinement

* Wanted by Andreas on 2026-10-11 and again 2026-12-26: rendered markdown
  is close to its source, headings keep their `#`, but links, tables,
  diagrams and formulas differ.
* **`=`**, the key that does this for JSON and XML: `view.format` gets the
  kind `markdown`. `enabled` true is the rendered view, and the default;
  false is the file's text, one source line to a line, with line numbers
  where they are on. The options `format.*` do not apply. The colours are
  the next story, markdown-source-colours.
* One rule for every document: `=` goes between as shown and as written.
  Diagrams and formulas need no key of their own.
* It stays the same document: history, marks, search and selection go on,
  and `t` and link commands work in both.

## Adjusted (2026-12-26, against `f93d5b19`)

* **Split** (it was 5 pts): this one, 7 pts, markdown-source-colours, 3 pts,
  and format-choice-kept, 2 pts, the same for JSON and XML.
* **JSON's way does not carry over.** There a layout option changes how the
  same blocks are laid out; markdown's blocks are paragraphs and tables. So
  the core makes a **second document of the same text**, id, path and
  revision: kind `source`, language `markdown`, one `line` block to a
  source line. Only the view holds it. Outline, links, anchors, history
  and marks go on reading the session's document. Not one big code block:
  that is laid out whole. The language is needed: a file that starts with
  `{` would otherwise be taken for JSON.
* **Contract** (the orchestrator puts it in `docs/` before the tests):
  * `view.format`: `kind` is also `markdown`. It starts rendered (`enabled`
    and `formatted` true); with `enabled` false the view shows the file's
    text as a source file is shown, with links that can be followed. No
    `reason` and no `job`. 1002 `view.not_data` is for a document that has
    only one view. `view.info` has `format` for markdown too.
  * Document model: a `token` span may carry a `link`, in a markdown
    document shown as written; layout puts it on the runs.
* **The choice is kept for the file** (Andreas, 2026-12-26, P122): a file
  shown as written is so again after the help, or after another document and
  back, until `=` is pressed again. The viewer remembers it by document for as
  long as it runs, also when the document was closed in between; not after
  quitting. Another file starts rendered. A small memory of its own, not
  part of the history: `nav.back` does not bring back an older choice.
* **Decided by the orchestrator:** the status line says
  `source`. The help, a CSV table and all other kinds have one view. No
  option and no flag of `pathlamp render`.

Traps:

* `reweave` in the viewer's `view.rs` (the implicit links come) and
  `follow` (a reload, change marks) show the session's document again: the
  source view must be made again from it, or it is gone a moment after `=`.
* `Document::new` numbers links by their position, and `nav.follow` looks
  the id up in the session's document: the ids must be kept.
* `uris` is filled only for the kind `markdown`, so the terminal's
  hyperlinks would be lost.
* Tokens are kept by path and revision, the same in both views: colours of
  one must not be painted on the other, nor chunks of a stopped job.
* The jobs of a `source` document extract symbols and publish
  `sym.upgraded`: not for this one.
* `set_document_format` returns early when the plan is unchanged; for
  markdown there is never a plan. Keep the flag apart from `format_asked`,
  and put it in `Shape`. The record view ends at `=`.

## Acceptance criteria

- [x] `view.format` on a markdown document gives `kind` `markdown`,
      `enabled` and `formatted` false, and the screen shows the source;
      again, both true and the rendered screen. `view.info` says the same.
- [x] Property: for any text and width, with `view.wrap` and
      `view.line_numbers` on and off, the rows are those of the same text
      opened as a `.txt` file. Front matter, reference definitions, HTML
      comments, fences, link targets and table dividers are there.
- [x] The cursor stays on its source line, and in the cursor mode on its
      character where both views draw it. The top line stays when the
      cursor then fits, and the very top of the document leads to the very
      top, front matter included. From a joined paragraph, a wrapped table
      row, a list in a quote, a code block and a drawn diagram. From a line
      that renders nothing it goes to the nearest row.
- [x] In the source view a match of a search is marked; `sel.yank` copies
      the source line, and a selection the file's text; the next heading,
      the contents pane and a mark land on the right line.
- [x] Links are selected, followed and copied there, with the ids of
      `doc.links`: in a table cell, over two lines, an image in a link, an
      implicit link.
- [x] The source view stays over a reload, one in the same turn as a key
      included, the implicit links, change marks, a resize, a new pane,
      `config.set` of a `view.*` option, and a link within the document and
      back.
- [x] The choice is kept for each file: after the help and back, after
      another document and back (`nav.back`, `doc.open`, a list, a pane),
      and after the document was closed and opened again, the file is shown as
      it was left, on its place, in the first frame. Another markdown file
      starts rendered. A new viewer remembers nothing.
- [x] The status line says `source` there, and nothing when rendered.
- [x] A document with one view (source code, text, CSV, a diff, the help, a
      list, a directory) gives 1002, says so, and keeps its place.
- [x] Markdown on standard input can be switched, and stays so as more
      comes. `pathlamp render` prints as before.
- [x] Switching a file of 1 MB lays out the window only (a budget test).

## Execution notes

* **Crates:** pathlamp-core, pathlamp-model, pathlamp-layout, pathlamp-tui.
* **Tests that change**, by the test writer: `format_command.rs` (markdown
  gives 1002, and no `format` in `view.info`) and `format_abort_place.rs`
  (the name `a.md`), in pathlamp-tui.
* **Depends on:** mermaid-diagrams, which changes the same places in the
  viewer.
* **Commands:** `view.format`.
* **Split roles** (P100). An opus review before the merge.
* **Model:** opus.

**Verified** 2026-12-26 by the orchestrator: the diff read; `xtask red` 22 of
22 (12 of the acceptance tests, 10 of the implementer's); two opus reviews:
the first found three defects (found links made the whole second document
again, the screen crept at `=` `=`, `nav.back` brought the other view's
sideways scroll), all mended; the second compared 4,026 screens over 1,386
switches without a wrong row, and 20,000 steps equal to `main` where nobody
asks for the source. The full `ci` at `13a32346`, 11,462 tests; tried in
tmux. Known and accepted: at 10 MB the first switch takes some 250 ms and
found links some 90 ms, longer than a frame.
