# A directory entry says what it is

As a client of the directory document
I want each entry to say whether it is a folder, a file, hidden or
unreadable, and whether it is open
so that a pane can draw it without guessing from its text.

## Refinement

* Today (`tree_document`, `crates/codeless-nav/src/directory.rs`) an
  entry is one line whose whole text, indentation included, is one
  link span; a folder is known only by a trailing `/` and an error by
  ` [error: …]`, both of which a file name can contain.
* Each entry's block carries its role: `directory` (with `expanded`),
  `file`, `symlink`, and the flags `hidden` (a dotfile, or ignored)
  and `error` (with the message), and its depth. The link span covers
  the name (with the folder's `/`) only; the indent and the error
  message are plain spans. `doc.text` of the document is unchanged.
* **Contract (the orchestrator, before dispatch):** the document
  model's block (`docs/architecture.md` and the document model
  description) gains the entry role; the directory document's
  description in `docs/` says so. Before 1.0 such changes are open.
* **Split roles:** none. **Points:** 5. **Model:** opus (a model
  change across nav and core).

## Acceptance criteria

- [ ] `doc.blocks` (or the command that returns blocks) of a directory
      document gives each entry its role, `expanded` for an open
      folder, `hidden` for `.gitignore`, `error` with the message for
      an unreadable folder, and its depth.
- [ ] A file named `odd/ [error: x]` (as far as the file system
      allows) is a `file`, not a folder or an error.
- [ ] `doc.links` of the document lists one link per entry whose range
      is the name only; `doc.text` is as before.

## Execution notes

* **Files:** `crates/codeless-model` (the block), `codeless-nav/src/
  directory.rs`, `codeless-core/src/commands/dir.rs` if needed, tests,
  the contract docs (by the orchestrator).
* **Depends on:** release 2 sanitise-line (both change
  `display_line`; that one first).
