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
