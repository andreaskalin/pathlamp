# A tags pattern is matched in bounded time

As a reader who opens a project with a `tags` file
I want a hostile `tags` file to be unable to stall a definition lookup
so that the viewer stays responsive on a project I did not write.

## Refinement

* **Found 2026-12-07** by the orchestrator's review of tags-provider
  (merged as 58aba893): `Pattern::matches`
  (`crates/codeless-index/src/tags.rs`) matches a ctags pattern that
  is not anchored at both ends with
  `line.windows(self.text.len()).any(|w| w == self.text)`, a naive
  substring search, O(n*m) for a line of n bytes and a pattern of m
  bytes. The `tags` file is part of the project being read, so it is
  untrusted. A crafted file with long unanchored patterns (a tags line
  is at most `BLOCK`, 64 KiB) against long lines of a target file (at
  most `LARGEST_SOURCE`, 2 MiB, which can be one line) makes one
  candidate cost seconds or more, and a query resolves up to
  `MOST_LOOKED_AT` (1000) candidates. Ordinary ctags output anchors
  patterns (`/^...$/`), so this is about hostile input only.
* **Where it runs (read 2026-12-07): on the main loop.**
  `sym.definition` calls `definitions` (`crates/codeless-core/src/
  commands/sym.rs`), which calls `symbols_named` and the registry's
  `Provider::answer` (`commands/providers/mod.rs`) in the command
  handler; `TagsProvider::answer` (`commands/providers/tags.rs`) calls
  `TagsFile::lookup` / `prefix`, which reaches `hints` and
  `Pattern::matches`. The tags provider never answers `Answer::Later`,
  so nothing moves it into a job. It breaks the hard rule that no
  command blocks the main loop for longer than a frame.
* **Bounds today:** `lookup` gives at most 200 hints
  (`MOST_OF_A_NAME`) and a query looks at most 1000 entries
  (`MOST_LOOKED_AT`), but `hints` stops only when `limit` hints are
  found, so unresolved patterns (the hostile case: nothing matches)
  all run: up to 1000 scans, each over a source file read once and
  cached per file (2 MiB at most), with no bound on bytes compared.
* **Fix:** search linearly or bound the work, in this order of
  preference.
  * `memchr` is in `Cargo.lock` only as a transitive dependency; it is
    not a dependency of `codeless-index` or listed in the workspace
    manifest, so adding `memchr::memmem` would be a new direct
    dependency (to record in `THIRD-PARTY.md`, `cargo deny check`).
    Prefer no new dependency: a bound is needed anyway.
  * A pattern longer than a limit (a few hundred bytes; a real
    definition line is short) is not matched: the candidate stays
    unresolved, not an error.
  * A total budget of bytes scanned per query (shared by all the
    candidates of one `hints` call, a few MiB); when it is used up the
    remaining pattern candidates stay unresolved. Candidates with a
    line number are unaffected.
  * With both bounds the naive search is at most budget-bounded, so the
    search itself may stay as is; a linear search (two-way or
    `memmem`) is optional.
* **Split roles:** none. It does not touch sanitising (the lines
  compared are never shown) and adds no work to the main loop; it
  bounds work that is already there. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] A hostile `tags` file (1000 entries of one name, each with a
      long unanchored pattern of tens of KiB that almost matches)
      against a source file with a 2 MiB line: one `lookup` finishes
      within a bound loose enough for a debug build on a loaded
      machine (a test that fails today), and gives no hint for those
      entries.
- [x] A property test: for any pattern and line, a bounded match that
      is allowed to finish agrees with the plain substring result, and
      any call stays within the byte budget.
- [x] Ordinary patterns still resolve: anchored (`/^...$/`), anchored
      at one end, and a short unanchored one, in a file under the
      budget.
- [x] The existing tags tests (`crates/codeless-index`, the provider
      tests in `codeless-core`) pass unchanged.

## Execution notes

* **Files:** `crates/codeless-index/src/tags.rs`, tests; `Cargo.toml`
  and `THIRD-PARTY.md` only if `memchr` is added.
* **Crates:** `codeless-index`.
* **Depends on:** tags-provider (merged, 58aba893).

## As built

* `Pattern::matches` in `crates/codeless-index/src/tags.rs` takes a
  byte budget and answers `Option<bool>`: `None` (unresolved, not an
  error) for a pattern over `LONGEST_PATTERN` (512 bytes), or for a
  line that costs (`len + 1`) more than what is left, which uses the
  budget up. `hints` shares one `SCAN_BUDGET` (8 MiB) over all the
  candidates of a call; entries with a line number are unaffected.
* The unanchored search is now Knuth-Morris-Pratt, linear in the line,
  with no new dependency (`memchr` not added).
* Tests: unit tests and two property tests in `tags.rs`; hostile and
  ordinary-pattern tests in `crates/codeless-index/tests/tags_hostile.rs`.
  The hostile test (1000 entries, 10 KiB patterns, a 2 MiB line) did
  not finish in 20 s before; after, it takes about 5 s in a debug
  build, nearly all of it parsing the 10 MB tags file, not matching.

Verified by the orchestrator (2026-12-07): ci, clippy (both feature sets), deny, red 1 of 1.
