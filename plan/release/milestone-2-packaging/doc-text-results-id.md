# `doc.text` takes an open document's id

As a reader (or a maintainer, for a test)
I want this bug fixed before 0.3
so that what codeless does, and what its tests say, can be trusted.

## Refinement

* **From the backlog** (moved 2026-10-30: bugs are fixed before the
  release, Andreas). As it was written there:

**`doc.text path=<results id>`** reads from disk and answers 1001,
while `doc.blocks path=` takes a document id (found by search 2's
results-document, 2026-10-18). A small fix: resolve an open
document's id before the disk.

* Test first: a `red:` commit that shows the bug (or, for a flaky
  test, the failure made reliable or its rate before and after),
  then the fix. If the cause turns out to be other than described,
  say so in "As built".
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] The bug is shown by a test that failed before the fix and
      passes after it; for a flaky test, 50 runs pinned to one CPU
      pass.

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.

## As built

* Cause as described: `doc.text` with a `path` always read the disk.
  A private `open_document(open, path)` (`open.get(&resolve_lenient(
  path))`) now serves both `doc.blocks` and `doc.text`
  (`crates/codeless-core/src/commands/doc.rs`).
* Side effect, accepted: `doc.text path=<an open file>` gives the text
  as loaded or last reloaded, not the file read again, as `doc.blocks`
  and a user command's `stdin = "document"` already did. The contract
  row says so.
* Tests in `crates/codeless-core/tests/search_tree_document.rs`: an
  open results document by id (whole and a range), a path neither
  open nor on disk (1001), a file on disk.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1.
