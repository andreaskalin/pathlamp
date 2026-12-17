# Killing a process group on macOS

As a reader who runs an external command
I want a command over its time to be killed with everything it forked
on macOS
so that nothing it started keeps running.

## Refinement

* Found in GitHub run 49739070710 (2026-12-16), job `macos`; sorted in [notes](notes.md), "GitHub run 49739070710".
* `crates/pathlamp-platform/tests/spawn_run.rs`
  `kill_group_ends_the_program_and_the_child_it_forked` (line 311):
  the kill returns `EPERM` ("Operation not permitted"). On macOS
  `killpg` of a group whose leader has exited and been reaped (or is
  a zombie) can be `EPERM` while members live. Find the cause; the
  kill must still reach the members; `EPERM` for a group already gone
  is not an error to the caller.

## Acceptance criteria

- [x] The test passes in the `macos` job; the change is covered on
      Linux by a unit test of the error mapping. **Split roles** (P100).

## Execution notes

* **Crates:** pathlamp-platform (signals/spawn). **Points:** 2.
  **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-16)

`group_already_gone` (ESRCH, EPERM) for both signals of `kill_group`.
Merged after `ci --affected`; ticked once the `macos` job passes.

## Verified (2026-12-17)

* GitHub run 49880498835 on `main` (f244f9fa): the story's tests pass in the macos job. Ticked.
