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
* Each block's line carries a span of kind `link`, with `kind:
  explicit` (it is synthesised directly, not detected from prose),
  targeting the entry's path.
* `nav.follow` on one of these links opens the entry: a file opens as
  its own document; a subdirectory opens as another `directory`
  document (`target-kinds`, milestone 2).
* Entry order matches `fs.list`'s order (directories first, natural,
  case-insensitive).
* `dir.open` is a layer-2, session-level command like `doc.open`: the
  directory document becomes the session's current open document.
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
  blocks, preserving cursor memory by entry name.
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
- [ ] `nav.follow` on one of these links opens the entry: a file
      target opens as a document, a subdirectory target opens as
      another `directory` document.
- [ ] The directory document's blocks are in the same order `fs.list`
      returns (directories first, natural order).
- [ ] `codeless ctl dir.open path=.` followed by `codeless ctl
      doc.blocks` shows the directory's entries through the command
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
* **Depends on:** listing, classify, nav/milestone-2 (follow).
* **Model:** sonnet.
