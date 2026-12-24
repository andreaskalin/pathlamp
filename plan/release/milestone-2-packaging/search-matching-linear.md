# Matching and positions cost what the text does, and can be stopped

As a reader of files with very long lines
I want a search to cost what the text does where that is possible
so that a longer line does not make it ever slower.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).

## Acceptance criteria

- [x] Positions are counted on from the match before: `e` on one line of 1 MB costs a
      few times one run of the engine at most (a ratio, in a budget test).
- [x] `dfa_size_limit` is set, its value and memory measured and told; the case of 7.8
      s, `(.{0,300}foo){3}` on a log of 10 MB, is reproduced first.
- [x] New functions, the nearest match from an offset in a direction with a count, and
      the matches within a range, equal what the full list gives: a property test
      over LF, CRLF, lone CR and no end of the last line, patterns, origins,
      directions, counts.
- [x] A flag to stop is looked at between matches and between pieces of whole lines.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-text. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). Before 0.2.0.

## The public shape (test writer)

In `crates/pathlamp-search/src/shown.rs`, stubs now. `find` and
`Matcher::find` stay as they are.

```rust
pub struct Stopped;
pub struct Reached { pub range: Range, pub wrapped: bool }

impl Matcher {
    fn first(&self, text, origin, direction, keep_going)
        -> Result<Option<Reached>, Stopped>;   // as `first_from`
    fn step(&self, text, origin, direction, count, keep_going)
        -> Result<Option<Reached>, Stopped>;   // as `step`
    fn overlapping(&self, text, start, end, keep_going)
        -> Result<Vec<Range>, Stopped>;        // as `overlapping`
}
// keep_going: impl FnMut() -> bool, as in `tree::search`
```

* Two reaching functions, because the list has two rules: `search.start` and
  `search.update` count a match at the origin (`first_from`), `search.next`,
  `search.prev` and the empty line do not (`step`).
* No index is returned: it needs every match before. `search.matches` keeps
  making the full list; the marks use the ranges only.
* A match that only touches an end of the range is left out, as `overlapping`
  does: ranges are half open, so it has no byte to draw.
* `Result` around `Option`: stopped is not "no match".
* `keep_going` is asked before anything is searched, then between pieces and
  between matches (at least once in 1,000 matches and once in 64 kB where the
  pattern stays in its line); after a false it is not asked again.
* A count is any `usize`: take it modulo the matches.

## Test writer's notes

* Tests: `shown_matches` (equal to the list), `shown_cost` (near the start is
  cheap), `search_stop`, `position_cost`, `engine_cache_cost`.
* The last passed with `dfa_size_limit` of 3, 4 and 10 MB in a temporary edit;
  it does not choose the value.
* A larger cache is no cure. `(.{0,300}foo){3}`, 10 MB of generated text,
  release build: 6 to 10 s by default; at 10 MB of cache 1.3 to 9.5 s; at 40 MB
  from 15 ms to 9 s, by the text; a log of repeated words stays near 6 s. At 1
  and 4 MB some texts were slower than by default. The cache is per automaton:
  peak memory grew by about the limit to 2.5 times it. So the stop flag and the
  worker are still needed.
* Compiling that pattern costs 20 ms in a release build, 300 ms in a debug one.
* Not bounded by any test: the cost of looking backward, or at rows far down.
  The next story needs it; pieces can be taken from the end where the pattern
  stays in its line.
* `step` itself overflows in a debug build on a huge `count` (`search.next
  count=18446744073709551615`); found by reading, not run.

## Settled by the orchestrator (2026-12-24)

* The shape as the test writer has it.
* `dfa_size_limit` is 4 MB. Measured, it cures some patterns and texts and not
  others, whatever the limit up to 100 MB; 10 MB gives little more, and a tree
  search has one cache for each of its threads. The design's hope that it is the
  cure is wrong: the worker (keys-never-wait-for-a-search) is.
* An empty pattern finds nothing and need not look at the flag.
* A count near the largest number must not overflow in `step` either
  (`search.next count=18446744073709551615`): corrected here, red test first.

## Implementer's notes

* `TextStore` has two functions more: `offset_to_pos_from`, a position counted on
  from a known one, and `line_starts`. `e` on one line of 1 MB (200,000 matches):
  5.7 s before, 10 ms after.
* `first` and `step` are one search from a split of the text: the matches after it
  and then those before it, or the other way round. Backward, a piece is searched
  forward and its last matches kept, no more of them than the count has left.
* A piece is at most 16 kB, or one longer line. The flag is asked before every run
  of the engine, so after every match, also an empty one.
* In one long line, and for a pattern that names a line end, a step reads from the
  start of the line or the text, and one that wraps can read it twice. A count
  beyond all the matches goes round once to count them, and then once more at most.
* Release build, a generated log of 10 MB, the full list, before and after:
  `needle` 1.2 and 1.0 ms, `\w+` 205 and 100 ms, `.` 1,020 and 470 ms;
  `(.{0,300}foo){3}` 4.3 and 2.6 s, on random characters 7.1 and 1.6 s.
* The tree search has one thread, not several: one cache. Its peak memory over 100
  files of 100 kB grew from 10 to 16 MB at most with that pattern, and not at all
  with an ordinary one, so 4 MB is no risk there.
* Other callers that ask for positions in order and could count on from the last:
  `located` (`pathlamp-index`), `items_of` (`data_outline.rs`) and `symbols`
  (`highlight.rs`) in `pathlamp-core`, which matter for JSON or minified code in one
  line; `parse_table` (`pathlamp-source`), the links of `implicit.rs` and
  `directory.rs` (`pathlamp-nav`), blame and diff (`pathlamp-git`), with short lines
  as a rule. `blocks.rs` (`pathlamp-markdown`) has a count of its own.

**Verified (orchestrator, 2026-12-24):** `xtask red` passed, 8 of 8; full `xtask ci`
passed. The orchestrator read the diff; the implementer's probe compared 92,000
answers with the full list, no difference. No separate review: for the daily one.
