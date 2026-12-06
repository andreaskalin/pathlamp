# The full path of the entry under the cursor

As a reader
I want the status line to show the full path of the entry the
directory pane's cursor is on
so that two names that look alike when cut can be told apart.

## Refinement

* While the directory pane has focus, the status line's file part
  shows the path of the entry under the cursor, relative to the
  project root, sanitised as file names are elsewhere in the status
  line.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] With the pane focused and the cursor on `src/very-long-…-parser.rs`,
      `view.render`'s status line shows the full relative path; moving
      the cursor updates it; leaving the pane shows the file again.

## Execution notes

* **Files:** `crates/codeless-tui/src/status.rs`, `dir_pane.rs`,
  tests.
* **Depends on:** dir-tree-look.

## As built

* Each directory entry's `Item` (`dir_pane.rs`) keeps the target of its
  block's first link: the entry's absolute path.
* The project root is `fs.root` for the directory document's path,
  dispatched in `view::follow` whenever a directory is current and kept
  in `ViewState::project_root`. A failed `fs.root` leaves the last root
  (or none: then the absolute path is shown).
* `ViewState::dir_entry_path` gives the entry under the pane's cursor,
  relative to the root, while `dir_shown`; `status::draw` uses it in
  place of the area's path and so cleans it (`clean`) and cuts it from
  the left as before. Leaving the pane makes `dir_shown` false, so the
  file shows again.
* Tests: `tests/dir_path_in_status.rs`.
