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
* **Decided by Andreas, 2026-11-15 (P86): stream, and skip files over
  8 MiB.** A file is read and matched line by line, so memory stays at
  about one line whatever its size. A file over **8 MiB** is not
  searched; the result counts it (`skipped_large: n`) and the results
  document says so (`3 files over 8 MiB not searched`); the option
  `search.max_file_size` (bytes, `0` for no limit) changes it. The
  limit is for response time (the search is for source files, rarely
  that large), not for memory. A pattern that can match a newline
  reads the file whole, under the same limit. Matching a file stops
  at the remaining result budget.
* Opening a huge file on purpose (`doc.open`) is not part of this
  story: markdown 5's large-files work already opens a 200 000-line
  file at once, and the reader chose the file.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] A file is matched line by line: memory does not grow with a
      file's size (a test of the reader with a long file and a
      counting allocator or a bounded buffer), and the matches are
      those of today for every line-bound pattern (property test).
- [ ] A file over the limit is not read (a sparse file far larger than
      the limit, and a low limit set by the option); the result counts
      it as skipped and the results document says so.
- [ ] A pattern that can match a newline still finds a match across
      lines, in a file under the limit.
- [ ] The matching of one file stops at the remaining result budget.
- [ ] `search.max_file_size = 0` searches every file, as now.

## Execution notes

* **Crates:** codeless-search (`tree.rs`, `lib.rs`), codeless-core
  (`commands/search_tree.rs`, the option).
* **Contract:** the `search.tree` row (`skipped_large`) and the option
  in `docs/configuration.md`, by the orchestrator.
* **Depends on:** none.
