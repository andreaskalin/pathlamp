# Results as a document

As a reader
I want project search results shown as a document I can navigate
so that history, marks and search work in the result list too.

## Refinement

* `search.tree`'s results materialise as a document of kind `results`,
  grouped by file: one block naming the file, then one block per
  match with the matched line's text and a link to its location
  (`docs/architecture.md` document kinds: "a search result list is a
  document, so history, marks and selection work in it without
  special cases").
* `codeless-search` returns raw match data (path, line text, `Range`);
  the `codeless-core` command handler assembles the `Document`,
  `Block`s and `Link`s, since `codeless-search` cannot depend on
  `codeless-model` (crate dependency table).
* The document updates in place as `search.progressed` events arrive:
  blocks are appended and the document's revision counter increases,
  never a full re-render that would discard what a client already
  drew.
* The document becomes the session's current document as soon as the
  job starts (see `tree-search`), and the search's own location is
  pushed onto navigation history at that same moment, so that going
  back with `nav.back` returns to where the search was started. The
  document fills in as results arrive; a reader can watch it grow
  without having navigated anywhere new.
* The job's result carries a document reference a client opens with
  `doc.open`/`doc.text`/`doc.blocks`, addressed like a path (for
  example `results:<job-id>`).
* Reaching the result cap appends a notice block stating so, never a
  silent truncation.
* Following a match's link opens the target file at the matched line
  through `nav.follow` and pushes history.

## Adjusted (2026-10-15, against the code)

* **What exists and is reused.** `commands/search.rs::results_document`
  builds a `results` document from `Entry { text, target }`: one `line`
  block per entry over a text of the entries' lines, each with a link
  span to its target, every line through `flat` (control characters
  replaced, then `sanitise`), as `search.filter_lines`,
  `sym.definition`, `sym.references` and `nav.follow` (nav 4) use it.
  The cross-file convention is `sym.rs::entries`: `path:line: text`
  with the path relative to the root, the target the absolute path
  with `%` as `%25` and `:line:col`, and a last line without a link
  for a notice (`not listed: N more`). `nav.follow` on such a target
  opens the file at the line and pushes history today. tree-search
  makes the empty `results:search.tree` document current at job start
  with `Open::jump_derived` (history pushed) and adds the progress
  hook `Jobs::on_progress`, which runs on the main thread before the
  event is published. `Open::reload(document, old_headings,
  new_headings)` replaces an open document in place one revision
  higher, re-anchors the cursor, history and marks, and raises the
  generation when the current location is in it; the viewer redraws a
  document whose generation rose (`view::follow`), so the growing
  list shows in today's viewer with no tui work. `BlockKind` has no
  "file" kind: a file-name block is a `line` block too.
* **What changes.**
  * The job's `on_progress` hook, left by the `search.tree` handler,
    appends the batch's matches to the entries it holds, grouped under
    their file as they arrive (a file's matches come together in walk
    order), rebuilds the document with `results_document` and puts it
    in place with `Open::reload` (no headings), so `doc.info`'s
    `revision` increases by one per batch and the cursor stays where
    the reader put it. No `doc.reloaded` is published for that (it
    would say "reloaded" on the status line at every batch); clients
    hear `search.progressed` (question 3). The hook does nothing when
    the document was replaced by a later search or closed.
  * The shape: per file one line `path` (relative to the root, a link
    to the file, target the absolute path) and under it one line per
    match, `  line: text` (two spaces, the 1-based line, the line's
    text as read), a link to `path:line:col` of the match's first
    range. Sanitising is `flat`'s, unchanged; a test with a matched
    line holding ESC and a bidi control is required. A heading block
    per file (which would give the contents pane and `] ]` for free)
    is noted for tui 7, not done here (question 5).
  * The cap notice is a last line with no link, worded like `sym`'s
    (`not listed: more than N matches`); the cap itself, its option
    and `capped` in the result are search-budget's. This story appends
    the notice when the engine reports the cap reached, with a fixed
    cap of 5 000 until that story makes it an option.
  * The result of the job names the document (`document:
    "results:search.tree"`); a client opens it with `doc.blocks path=`
    and `doc.text path=`, which take an id as they do for
    `results:filter_lines:<path>` today. No `doc.open` of an id: there
    is nothing on disk.
  * The last criterion duplicated tree-search's and is dropped here.
* **Files touched:** `crates/codeless-core/src/commands/search_tree.rs`
  (the hook, the entries, the shape), `commands/search.rs` (only if
  `Entry`/`results_document` need a visibility change), tests under
  `crates/codeless-core/tests/`.
* **Split roles:** none. File content reaches the terminal through
  `flat`, which is not changed; if the implementer finds a reason to
  change `flat` or `sanitise`, stop and report: that would make the
  story split-roles.
* **Points:** 5, unchanged.
* **Model:** sonnet.

## As built (2026-10-18)

* **The hook cannot reach the documents.** `Jobs::on_progress` takes an
  `FnMut(&Value) + Send`, and `Open` is another slot of the registry,
  so the hook only queues the progress it is given (a shared queue, as
  `links.rs` shares its store). `search_tree::grow(registry)` lets the
  queued batches into the entries held (`Growth`, a slot of its own,
  replaced by each search) and puts the rebuilt document in place with
  `Open::reload`, one revision per batch. The session runs it after
  `collect_jobs`, `wait_job` and every `dispatch` (which covers
  `job.wait`), so the blocks are in place before a client that heard
  `search.progressed` can ask. `jobs/mod.rs` changed only by dropping
  the `expect(dead_code)`.
* **Shape** as adjusted: a file line (the relative path, link to the
  absolute path, `%` as `%25`), then `  line: text` with a link to
  `path:line:col`. `flat` and `sanitise` are unchanged; entry text goes
  through `results_document`, so file names are `flat` too. The JSON of
  `files` and `batch` keeps the real path: it is data, not shown.
* **Non-UTF-8 paths** stay `to_string_lossy`: shown with U+FFFD, and
  the link of such a file does not resolve. Known, not fixed here.
* **Cap**: a fixed `RESULT_CAP` of 5 000 in the handler; the 5 001st
  match is dropped and the notice `not listed: more than 5000 matches`
  is the last line, once. The engine is not told to stop (search-budget).
* **`doc.text path=<id>`** does not take a results id (it reads the
  disk); `doc.blocks path=` does. Left as it is; `doc.text` without a
  path shows the current document. The acceptance criteria need only
  that.
* Tests: `crates/codeless-core/tests/search_tree_document.rs`.

## Acceptance criteria

- [x] The document a `search.tree` job fills has `doc.info` reporting
      `kind: "results"`, path `results:search.tree`.
- [x] `doc.blocks` on it shows one file-name `line` block per matched
      file (its text the path relative to the root, linked to the
      file), followed by that file's match blocks (`  line: text`,
      linked to `path:line:col`), files in walk order, matches in line
      order.
- [x] After a `search.progressed` event, `doc.blocks` shows more blocks
      than before it and `doc.info`'s `revision` has increased; the
      blocks are there when the subscriber sees the event, not later.
- [x] `nav.follow` on a match's link opens the target file at the
      matched line and column and pushes a history entry; on a
      file-name link, at line 1.
- [x] A search that reaches the result cap ends with a last block
      without a link that says so, present in `doc.blocks` once.
- [x] A matched line holding ESC, a C1 control and a bidi control is
      shown with them replaced, in `doc.text` and in the block's span.
- [x] A cursor moved to line 3 of the results (`nav.goto`) stays on
      line 3 while later batches land; a second `search.tree` replaces
      the document and the hook of the first job appends nothing to
      it.

## Execution notes

* **Crates:** codeless-search (match data), codeless-model (results
  document, assembled in codeless-core), codeless-nav (links)
* **Commands:** `search.tree` (result shape); `doc.blocks`, `doc.text`,
  `doc.info` (existing, address a results document)
* **Depends on:** tree-search
* **Model:** sonnet
