# A huge file does not exhaust memory in a tree search

As a reader searching a repository I cloned
I want a search across the tree to stay within bounded memory
so that one huge file (a data dump, a build artifact, a planted file)
cannot stall or kill the viewer.

## Refinement

* **Found 2026-11-15** by a Codex security review (asked for by
  Andreas; checked by the orchestrator against the code).
  `codeless-search/src/tree.rs` `read_and_match` reads each file whole
  (`std::fs::read`), makes a `TextStore` of it and collects every
  matching line before the result cap is applied. Nothing limits a
  file's size. A matcher's match can span lines, so reading line by
  line would change results.
* **⚠️ Decision for Andreas (product: the limit and how it shows).**
  Recommended default: a file larger than **64 MiB** is not read by a
  tree search; the result says how many files were skipped and why
  (`skipped_large: n`, and a line in the results document such as
  `2 files over 64 MiB not searched`); an option
  `search.max_file_size` (bytes, `0` for no limit) changes it. Also:
  stop matching a file as soon as the remaining result budget is used
  (`Matcher::lines` with a cap), which costs nothing. The alternative
  is streaming with a bounded window (no skipped files, more work, and
  a match longer than the window is missed).
* Opening a huge file on purpose (`doc.open`) is not part of this
  story: markdown 5's large-files work already opens a 200 000-line
  file at once, and the reader chose the file.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] A file over the limit is not read (a test with a sparse file far
      larger than the limit, and a low limit set by the option); the
      result counts it as skipped and the results document says so.
- [ ] The matching of one file stops at the remaining result budget.
- [ ] `search.max_file_size = 0` searches every file, as now.

## Execution notes

* **Crates:** codeless-search (`tree.rs`, `lib.rs`), codeless-core
  (`commands/search_tree.rs`, the option).
* **Contract:** the `search.tree` row (`skipped_large`) and the option
  in `docs/configuration.md`, by the orchestrator.
* **Depends on:** Andreas's answer on the limit.
