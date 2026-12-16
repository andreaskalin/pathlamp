# Following changes works on macOS

As a reader on macOS
I want `user.changes` (following what an agent changes) to work
so that the feature the tool is built around is there on every
platform it claims.

## Refinement

* **Found 2026-12-13** by GitHub run 49135560690 (job `macos`, after
  server-tests-macos let the servers start): every test of
  `crates/pathlamp/tests/changes.rs` gets error 1004, kind
  `changes.unwatchable`: "cannot watch …/project: the kqueue file
  watcher cannot watch a tree by its directories". The program says so
  clearly; the feature does not work on macOS.
* **Why:** `Cargo.toml` (line 51) builds `notify` with `macos_kqueue`
  only: "`macos_fsevent` links a framework; `macos_kqueue` is pure Rust
  over libc". kqueue watches open file descriptors, so a tree needs one
  per file and directory; the code refuses a tree watch on it.
* **Decided 2026-12-16 (Andreas): option 1, FSEvents (P101).** The question was:
  **Decision for Andreas** (background in his words: the macOS
  watcher choice was made to avoid linking anything beyond libc; this
  feature needs a tree watch):
  1. Build `notify` with `macos_fsevent` on macOS: FSEvents watches a
     tree natively; it links Apple's CoreServices framework, a system
     framework that is on every Mac (no C code is compiled; the
     "no C dependencies" rule is about building C).
  2. Keep kqueue and watch the tree with one descriptor per directory
     and file: works, but hits the open-files limit on large trees.
  3. Leave `user.changes` unavailable on macOS and say so in the docs.
  Recommended: 1.
* **Also the watcher's (found 2026-12-14 by macos-test-assumptions):**
  `crates/pathlamp-tui/tests/mouse_follow.rs` fails on macOS because
  `user.follow state=start` needs a tree watch (1004
  `changes.unwatchable`), not because of `/private/var`.
* After the decision, the `macos` job's next failure gets its own story,
  named in its `continue-on-error` comment.

## Acceptance criteria

- [x] `crates/pathlamp/tests/changes.rs` passes in the `macos` job (or,
      for option 3, is skipped there with the documented reason).
- [x] The `macos` job passes, or its next failure has a story named in
      its `continue-on-error` comment.

## Execution notes

* **Crates:** pathlamp-fs (the watcher), `Cargo.toml`; THIRD-PARTY.md
  and `cargo deny` if the feature set changes.
* **Depends on:** nothing now (P101).
* **Points:** 3 (option 1; re-estimate for 2).
* **Model:** sonnet.

## As built (2026-12-16)

* `notify` with `macos_fsevent` (P101); `refuse` kept for kqueue, which
  the BSDs still get. New crate `fsevent-sys` (MIT, no C compiled).
* GitHub run 49739070710 (`ci-changes-on-macos`, a CI-only branch with
  the workflow as on `origin`): `crates/pathlamp/tests/changes.rs`
  passes on macOS; the macOS job went from 22 failing test executables
  to 13. The two watcher tests still failing are
  [unwatched-on-macos](unwatched-on-macos.md), named in the job's
  `continue-on-error` comment with socket-at-lock-file-macos and
  term 5's macos.
