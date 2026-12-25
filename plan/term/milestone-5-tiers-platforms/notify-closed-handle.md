# A watch that ends on Windows reads no directory that is not its own

As a reader on Windows
I want the watching of files to end cleanly
so that nothing in pathlamp stands still because of it.

## Refinement

* **Found 2026-12-25** by the `windows` job on `main` (run 51820243225): a test of
  `windows_names` did not end in 60 seconds. It happened in 17 of about 7,300 runs of the three
  tests side by side, never with one at a time.
* **The cause, from the stacks of a hung process** (run 51824240036): `notify` 8.2.0 closes a
  watched directory's handle before the last completion has run. A change already on its way
  makes it read again on that number, which Windows may have given to somebody else by then:
  here the test's clean-up, listing the same directory. The two kept each other going for ever.
* The end of pathlamp does not wait for that thread. A watch that ends during a session could
  have met a directory that pathlamp was listing, and then no later watch would have begun.
* `notify` 8.2.2 closes the handle after the completion, and mends this by name. The manifest
  asks for it, so that `cargo install` cannot take an older one.

## Acceptance criteria

- [x] The three tests side by side on GitHub's Windows, as often as they failed before: no hang.
- [x] The full suite passes with 8.2.2, and `cargo deny check`.

## Execution notes

* **Crates:** the workspace manifest. No behaviour of ours (`--allow-none`).
* **Points:** 1. **Model:** opus. Before 0.2.0.

**Verified (orchestrator, 2026-12-25):** 5,578 runs on GitHub's Windows without a hang (run
51824772507), where 8.2.0 hung on each of four machines (run 51824240036, after 9 to 590). On macOS,
where 8.2.2 has another binding to the system, pathlamp-fs passes on Intel and arm64 (run
51824776721). Full `xtask ci` passed on b984ebea.
