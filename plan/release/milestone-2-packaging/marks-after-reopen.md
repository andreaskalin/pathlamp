# A file closed and opened again has its change marks

As a reader who follows what an agent changes
I want the marks of changed lines also after I closed the file
so that I see what is new.

## Refinement

* **Found 2026-12-24** by the implementer and the review of
  reload-then-command; both older, also with one command per request.
* **Lost:** `f.txt` with a changed line marked `~`, `doc.reload`, `doc.close`,
  `doc.open`: no marks, also after every job has ended, until the next reload.
  `Marks::take` in `crates/pathlamp-tui/src/marks.rs` drops marks of a lower
  revision than it holds, and an opened file starts at revision 1 again.
* **Wrong for a moment:** close, change another line on disk, open: the old
  marks are drawn on the new text until the `git.marks` job ends. `Marks::of`
  compares path and revision, not the `Edition` that reload-then-command
  brings.

## Acceptance criteria

- [ ] After close and open, with and without a reload before and a change on
      disk between, the marks are those of the text shown once the job has
      ended, and never of another text before.
- [ ] The same behind the directory pane and after `nav.back` to a closed
      file.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After reload-then-command.
* **Points:** 2. **Model:** sonnet.
