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

## As built

* `codeless_search::tree`: `search` and `search_list` take a `Limits`
  (`cap`, `max_file_size`, `0` for none) in place of the bare cap, and
  `Searched` has `skipped_large`. The size is read with
  `fs::metadata` before the file is opened; a file over the limit is
  counted and not opened (`search_list` too, though it checks nothing
  else).
* **Line-bound detection** is read from the compiled pattern:
  `Matcher::is_line_bound` parses it with `regex_syntax` (with the
  matcher's case and multi-line flags) and is true when no literal or
  class (Unicode or byte) holds a line feed and the pattern has no
  `\A` or `\z` look-around (which is what `^` and `$` become with
  `(?-m)`). So `\s`, `[^a]`, `\W`, `(?s).`, `\n`, `\x0A` and a plain
  pattern with a newline read the file whole; `.`, `^`, `$`, `\b` do
  not. This is conservative: a pattern that is not provably line-bound
  reads whole, under the limit.
* **Streaming:** `LineReader` splits a `BufRead` at LF, CRLF and lone CR
  (as `TextStore` does), each line kept with its terminator; each line is
  made a `TextStore` and matched with the same `Matcher::lines`, and its
  line number and byte offsets are shifted to those of the whole text.
  Matching a file stops at the first line beyond the remaining budget.
* **Known difference:** a match across a lone CR, which `.` can make
  in the whole text (`a.b` on `a\rb`), is not found when streaming, and
  `^` matches after a lone CR. Documented in `docs/configuration.md`.
* **Memory test:** `reading_a_file_line_by_line_holds_one_line_not_the_file`
  streams 16 MB of lines from a source that makes them on demand and
  checks the line buffer never grows beyond 64 bytes. It shows the reader's
  buffer is bounded by the longest line, not that the process holds no
  other memory. The property test compares the streamed matches (lines,
  offsets, columns, and the cap's `beyond`) with `Matcher::lines` of the
  whole text, for line-bound patterns, text with CRLF, invalid UTF-8,
  multi-byte letters and a last line without a newline.
* The option `search.max_file_size` is in `codeless-config`
  (`DEFAULT_MAX_FILE_SIZE`); the notice line is `<n> file(s) over <N> MiB
  not searched`, in bytes when the limit is no whole number of MiB.
