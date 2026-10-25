# Fuzzy matching

As an implementer of a later story
I want a pure fuzzy-matching function over frizbee
so that file and heading finders share one scoring and highlighting implementation.

## Refinement

* `codeless-search` gains a thin wrapper around frizbee (MIT), per
  `docs/architecture.md`'s stack table and decision D2 in
  `docs/decisions.md`: frizbee over nucleo, which is MPL-2.0
  (`docs/research/code-intelligence.md` section 7).
* Signature: `fuzzy_match(query: &str, candidates: &[&str]) ->
  Vec<FuzzyMatch>`, `FuzzyMatch { index, score, positions:
  Vec<usize> }`. `positions` are matched character indices into the
  candidate, so a client can highlight them.
* Results are sorted by descending score; ties are broken by input
  order (verified against frizbee's own documented tie-breaking, not
  assumed).
* Pure function: no I/O, no session state. `file-finder`,
  `heading-finder` and `list-filter-fuzzy` all call it.
* An empty query returns every candidate, unfiltered, each with an
  empty `positions` list and a neutral score, so callers can use it as
  "no filter" with no special case.
* Out of scope: this story does not walk files or read a document's
  outline; it only scores a given candidate list.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.** `codeless-search`
  (`crates/codeless-search/src/lib.rs`) holds the matcher of search 1
  (`Query`, `Matcher`, `find`, `matching_lines`), `tree` (search 2) and
  `history` (search 2); it depends on `codeless-text` and
  `codeless-fs` only, and no fuzzy crate is in the tree. Search 1's
  smart case is `is_insensitive`/`has_upper_case` in `lib.rs`: the
  same rule applies here (milestone question 8). Layer-1 commands with
  no session are registered as `text.search` is in
  `commands/text.rs` (`register_with_state` on a unit slot, `Layer::Primitive`).
* **What changes.**
  * **The engine is in-house unless Andreas says frizbee** (milestone
    question 1). A new module `crates/codeless-search/src/fuzzy.rs`:
    `fuzzy_match(query, candidates) -> Vec<FuzzyMatch>` as the story
    signs it, over `IntoIterator<Item = &str>` so a caller need not
    collect, plus `fuzzy_score(query, candidate) -> Option<(i64,
    Vec<usize>)>` for one candidate, which `dir.filter`'s predicate
    uses. The scoring is fzf-v1's idea: every character of the query
    must appear in the candidate in order (smart case); the best of
    the possible alignments scores a fixed amount per matched
    character, a bonus for a character at a word start (the first
    character, after `/`, `\`, `_`, `-`, `.`, a space, or a lower-case
    letter before an upper-case one) and for a run of consecutive
    matches, a penalty per gap, and a shorter candidate wins a tie.
    `positions` are indices of the characters (`char`s, not bytes) of
    the candidate, strictly increasing. Sorted by score descending,
    ties by input order; the empty query gives every candidate in
    input order with score 0 and no positions. The frizbee variant,
    if chosen, is the same signature over `frizbee::Matcher`
    (`Cargo.toml`, `deny.toml` unchanged for MIT, a line in
    `THIRD-PARTY.md`, and the workspace `rust-version` raised to 1.89).
  * **The command `text.fuzzy`** (milestone question 2): `pattern`,
    `candidates` (strings), result `matches[] {index, score,
    positions}` in rank order. Layer 1, no session. Registered in
    `commands/text.rs` beside `text.search`. It is how a script, the
    tui's panes (list-filter-fuzzy) and the acceptance tests reach the
    matcher.
  * The story's "verified against frizbee's documented tie-breaking" is
    dropped: the tie-break is this story's own rule.
* **Files touched:** `crates/codeless-search/src/fuzzy.rs` (new),
  `crates/codeless-search/src/lib.rs` (`pub mod fuzzy`, the module doc
  line that lists the modules), `crates/codeless-core/src/commands/text.rs`
  (`text.fuzzy`), the command lists in `crates/codeless-core/tests/commands.rs`,
  `tests/discover.rs` and `crates/codeless/tests/run.rs`, a test under
  `crates/codeless-core/tests/` for the command, the unit and property
  tests in `fuzzy.rs`.
* **Split roles:** none.
* **Points 3 → 4**: the command and its tests.
* **Model:** sonnet.

## Acceptance criteria

- [x] `fuzzy_match("arch", ["docs/command-api.md",
      "docs/architecture.md", "crates/codeless-search/src/lib.rs"])`
      ranks `docs/architecture.md` first and leaves out the file whose
      name does not contain `a`, `r`, `c`, `h` in order.
- [x] A candidate equal to the query outranks one that merely contains
      it; a match at a word start (`docs/arch…` for `arch`) outranks
      the same characters inside a word (`research`); a run of
      consecutive matches outranks the same characters spread out.
- [x] Property test: for any query and candidate list, every match's
      `positions` are strictly increasing indices of the candidate's
      characters that spell out the query's characters in order (smart
      case: equal ignoring case when the query has no upper-case
      letter), and the result is sorted by score descending, ties in
      input order.
- [x] An empty query returns every candidate in input order, each with
      score 0 and an empty `positions` list; a query with a character
      absent from a candidate excludes that candidate.
- [x] `text.fuzzy pattern=arch candidates='["docs/command-api.md",
      "docs/architecture.md"]'` through `dispatch` and through
      `codeless run` gives `matches` with `index` 1 first, its `score`
      and `positions`; an empty `candidates` list gives no matches,
      not an error.

## As built

* `crates/codeless-search/src/fuzzy.rs`: `fuzzy_match` (over
  `IntoIterator<Item = &str>`), `fuzzy_score` and `FuzzyMatch`. No
  dependency. A dynamic programme over (query character, candidate
  position) finds the best alignment in O(query x candidate): 16 per
  matched character, +10 at a word start, +12 for a match right after
  the previous one, -3 for the first skipped character of a gap and -1
  for each further one, -1 per candidate character (so the shorter
  candidate wins a tie). Smart case reuses search 1's rule (no
  upper-case letter in the query means insensitive).
* `text.fuzzy` in `commands/text.rs`, layer 1, unstable; tests in
  `crates/codeless-core/tests/text_fuzzy.rs` and `tests/run.rs`.
* Criteria: 1 to 4 are proven by the unit tests and the property
  test in `fuzzy.rs`; 5 by `text_fuzzy.rs` and
  `text_fuzzy_prints_the_same_matches_as_the_dispatcher`.
* No deviation. The constants are this story's choice, not a contract.

## Execution notes

* **Crates:** codeless-search (the matcher), codeless-core
  (`text.fuzzy`)
* **Commands:** `text.fuzzy` (new)
* **Depends on:** none
* **Model:** sonnet
