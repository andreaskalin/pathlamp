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

## Acceptance criteria

- [ ] The document produced by a `search.tree` job has `doc.info`
      reporting `kind: "results"`.
- [ ] `doc.blocks` on it shows one file-name block per matched file,
      followed by that file's match blocks, in walk order.
- [ ] Calling `doc.blocks` again after a `search.progressed` event
      shows more blocks than before, and the document's revision has
      increased.
- [ ] `nav.follow` on a match's link opens the target file at the
      matched line and pushes a history entry.
- [ ] A search that reaches the result cap appends a notice block,
      verified present in `doc.blocks`.
- [ ] `nav.back` called right after `search.tree` starts (before the
      job finishes) returns to the document and position the search
      was started from, confirming history was pushed at job start.

## Execution notes

* **Crates:** codeless-search (match data), codeless-model (results
  document, in codeless-core), codeless-nav (links)
* **Commands:** `search.tree` (result shape); `doc.open`, `doc.blocks`,
  `doc.text` (existing, address a results document)
* **Depends on:** tree-search
* **Model:** sonnet
