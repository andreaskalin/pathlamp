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

- [x] `doc.blocks` (or the command that returns blocks) of a directory
      document gives each entry its role, `expanded` for an open
      folder, `hidden` for `.gitignore`, `error` with the message for
      an unreadable folder, and its depth.
- [x] A file named `odd/ [error: x]` (as far as the file system
      allows) is a `file`, not a folder or an error.
- [x] `doc.links` of the document lists one link per entry whose range
      is the name only; `doc.text` is as before.

## Execution notes

* **Files:** `crates/codeless-model` (the block), `codeless-nav/src/
  directory.rs`, `codeless-core/src/commands/dir.rs` if needed, tests,
  the contract docs (by the orchestrator).
* **Depends on:** release 2 sanitise-line (both change
  `display_line`; that one first).

## As built

* `codeless-model`: `Block` has `entry: Option<DirEntry>` (absent in
  JSON when `None`); `DirEntry { role, depth, expanded, hidden, error }`
  with `expanded` and `hidden` left out when false; `EntryRole` is
  `directory`, `symlink`, `file`.
* `codeless-nav` (`directory.rs`): `TreeNode` has a new `expanded`
  flag, because an open folder with nothing in it has no children to
  tell it by. `tree_document` gives each line up to three spans: the
  indent (`text`), the name with a folder's `/` (`link`), the error
  (`text`); an empty part has no span. The text is unchanged. Role:
  `directory` when `is_dir_like`, else `symlink` for `Kind::Symlink`,
  else `file`. `hidden` is a name starting with `.` only; `error` is
  the sanitised message.
* `codeless-core` (`dir.rs`): `grow` and `dir.expand`/`dir.collapse`
  set and clear `TreeNode::expanded`; the `dir.open` and `dir.expand`
  doc strings describe `entry` and the name-only link.
* **Not done: "ignored" entries.** The listing is made with
  `ignore: false` and an `Entry` does not know whether ignore rules
  match it, so `hidden` is true only for dotfiles. Knowing it needs
  a `codeless-fs` addition (I/O while listing).
* AC2 test: Linux allows no `/` in a name, so the file is named
  `odd∕ [error: x]`, with U+2215 DIVISION SLASH.
* No existing test changed; no `codeless-tui` code changed (a pane
  click goes by line, and `view.follow` with no focused link enters the
  entry under the cursor).
