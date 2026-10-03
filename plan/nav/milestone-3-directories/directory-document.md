# Directories as documents

As a reader
I want a directory listing to be an ordinary document I can navigate
so that history, marks, search and selection work in it without
special cases.

## Refinement

* `dir.open { path }` opens a document of kind `directory`
  (`docs/architecture.md`'s document kinds), built from `fs.list`'s
  entries: one `line` block per entry, the same block kind source
  files use, per the design stance "Directories are documents."
  `DocumentKind::Directory` and `BlockKind::Line` exist in
  `codeless-model`. The document's text is synthetic, one entry name
  per line (directories with a trailing `/`), so every block has a
  valid source range; the session keeps the `Document`, keyed by the
  directory's resolved absolute path.
* Each block's line carries a span of kind `link`, with `kind:
  explicit` (it is synthesised directly, not detected from prose),
  targeting the entry's path.
* `nav.follow` on one of these links opens a file entry like any link
  (as its own document). A link to a subdirectory opening as a
  `directory` document is `target-kinds`' job.
* Entry order matches `fs.list`'s order (directories first, natural,
  case-insensitive).
* `dir.open` is a layer-2, session-level command like `doc.open`: the
  directory document becomes the session's current document, the
  current location is its first entry (P1, P17) and the generation is
  raised. It pushes no history by itself (`dir.enter` and `dir.up`
  are the jumps, in `cursor-memory`).
* The session-level reading commands work on it without `path`:
  `doc.blocks`, like `doc.outline` and `doc.links`, takes `path?`
  defaulting to the current document (signatures, Layer 1 note; added
  by core 2, session-state).
* `dir.sort { by: name | size | mtime | kind, reverse: bool = false }`
  re-sorts the currently open directory document's entries in place by
  the given key, replacing the order `fs.list` produced when the
  document was opened. This is session state on the open directory
  document, distinct from `fs.list`'s own `sort?` parameter, which
  only affects the order a fresh listing is built in.
* `dir.toggle_hidden { enabled? }` sets whether hidden (dotfile)
  entries are shown in the currently open directory document; omitting
  `enabled` flips the current state. It re-lists with `fs.list`'s
  `hidden` parameter set accordingly and replaces the document's
  blocks. The session cursor stays on the same entry name when it is
  still listed, else on the nearest entry.
* Both `dir.sort` and `dir.toggle_hidden` act on the currently open
  `directory` document only; they return error 1001 when no directory
  document is open.
* Out of scope: reacting to filesystem changes after opening. `dir.open`
  produces a snapshot at open time, same as `fs.list`; watch-driven
  refresh is a separate, later concern.

## Acceptance criteria

- [ ] `dir.open path=.` returns a document of kind `directory` with
      one `line` block per entry from `fs.list path=.`.
- [ ] Each block's line span carries a link whose target is that
      entry's path.
- [ ] `nav.follow` on one of these links to a file opens that file
      as a document.
- [ ] The directory document's blocks are in the same order `fs.list`
      returns (directories first, natural order).
- [ ] `codeless ctl dir.open path=.` followed by `codeless ctl
      doc.blocks` (no `path`, the current document) shows the directory's entries through the command
      line.
- [ ] `dir.sort by=size` on an open directory document reorders its
      blocks by entry size, ascending; `dir.sort by=size reverse=true`
      reverses that order.
- [ ] `dir.toggle_hidden enabled=true` on an open directory document
      adds dotfile entries to its blocks; `dir.toggle_hidden
      enabled=false` removes them.
- [ ] `dir.toggle_hidden` called with no `enabled` parameter flips the
      current state: called twice in a row restores the original set
      of visible entries.
- [ ] `codeless ctl dir.open path=.` followed by `codeless ctl
      dir.sort by=mtime` and `codeless ctl dir.toggle_hidden` exercises
      both commands through the command line.

## Execution notes

* **Crates:** codeless-nav, codeless-fs, codeless-core.
* **Commands:** dir.open, dir.sort, dir.toggle_hidden.
* **Depends on:** listing, classify, nav/milestone-2 (follow, for
  the one follow criterion).
* **Model:** sonnet. Re-estimated 3 → 5: the synthetic document,
  session state, sort, hidden toggle and nine criteria.
