# Up and enter from a file

As a reader
I want "up" from a file to open its directory with the file selected,
and "enter" on a file entry to open the file
so that the directory pane is one step away from any file and back.

## Refinement

* Added by `docs/decisions.md`, P29: the directory pane makes the
  directory the session's current document while it has focus, and
  needs these two steps to get there and back.
* `dir.up` from a document that is not a directory opens that
  document's parent directory as a jump, with the cursor on the
  document's entry: P27 applied to files (vinegar's `-`). When the
  entry is not listed (a dotfile with hidden files off), cursor memory,
  then the first entry, as P27 says. Today `dir.up` requires a
  directory document (`1001 dir.no_directory`); that requirement goes
  for this case only.
* `dir.enter` on a file entry opens the file as `nav.follow` would: a
  jump, returning the `location`, with the same refusals: `1003
  fs.binary_file`, and for an image, which is not opened, `1003` with
  `data.kind = "fs.image"`, its `path`, and `width` and `height` when
  the header gives them (orchestrator, 2026-10-04). The entry is recorded in the directory's cursor
  memory first, so `dir.up` from the file lands on it. Today this is
  error 1001.
* Both return the new location, as they already do for directories.
* With no document open, both stay error 1001.

## Acceptance criteria

- [x] `dir.up` with a markdown file current opens its parent directory
      with the cursor on the file's entry, and `nav.history` gains one
      entry.
- [x] `dir.enter` on a file entry returns the opened file's `location`
      (line 1), pushes one history entry, and `nav.back`
      returns to the listing on that entry.
- [x] `dir.enter` on a binary file entry returns error 1003
      `fs.binary_file` and changes nothing.
- [x] Property test: for any file entry of a fixture directory,
      `dir.enter` then `dir.up` lands the cursor on that entry.
- [x] `codeless ctl dir.up` with a file open exercises the command
      through the dispatcher.

## Execution notes

* **Crates:** codeless-core (codeless-nav if a pure helper is needed).
* **Commands:** dir.up, dir.enter (extended).
* **Depends on:** cursor-memory, target-kinds.
* **Model:** sonnet.
