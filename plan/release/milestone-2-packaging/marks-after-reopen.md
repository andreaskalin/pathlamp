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

- [x] After close and open, with and without a reload before and a change on
      disk between, the marks are those of the text shown once the job has
      ended, and never of another text before.
- [x] The same behind the directory pane and after `nav.back` to a closed
      file.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After reload-then-command.
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-24)

* **Lost, the cause:** `Marks::take` drops the new text's marks, revision 1,
  for the held ones of revision 2.
* **Wrong for a moment, the cause:** `Marks` knows a text by path and
  revision; a `git.marks` result names no other. Nothing drops what is held
  when a file is closed.
* **The core is right** in every case tested: the job of a closed file is
  cancelled, and close and open in one request start a new one.
* **Test seam** (in the red commit): `Session::hold_git_marks`, a hook each
  `git.marks` job calls after it has compared, as the other `hold_*`.
* **Files** in `crates/pathlamp-tui/tests/`: `marks_after_reopen.rs` (24 red:
  a reload before, a change on disk, or both; by `doc.open`, `nav.back`,
  behind the directory pane; one request and several),
  `marks_after_reopen_guards.rs` (unchanged without a reload; an old job that
  ends last), `marks_reopen_common/`, `job_gate_common/`.
* **The rule the tests state:** while the new text's job runs, no mark is
  shown that is not one of that text's (none is fine); then exactly its marks.
* **Not tested:** a user's hook on `doc.closed` that opens the same file
  again runs before the core looks at the open files (`settle` in
  `crates/pathlamp-core/src/session.rs`), so, from reading, no new job starts.

## Settled by the orchestrator (2026-12-24)

* The hook `Session::hold_git_marks` for tests is accepted: hidden, as the
  other `hold_*` are.
* A user's hook on `doc.closed` that opens the same file again: look at it, and
  correct it if it is small, with a red test.

**Verified (orchestrator, 2026-12-24):** one branch for marks-after-reopen and
toc-blank-after-dir-pane: `xtask red` passed; full `xtask ci` passed. The
acceptance tests are unchanged by the implementer; the diff was read by the
orchestrator. Links found in the background, lost the same way, are corrected
too. Left, from reading: a session without a client that closes and opens a
file in the lines of one user command may get marks of the old text.
