# Matching and positions cost what the text does, and can be stopped

As a reader of files with very long lines
I want a search to cost what the text does where that is possible
so that a longer line does not make it ever slower.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).

## Acceptance criteria

- [ ] Positions are counted on from the match before: `e` on one line of 1 MB costs a
      few times one run of the engine at most (a ratio, in a budget test).
- [ ] `dfa_size_limit` is set, its value and memory measured and told; the case of 7.8
      s, `(.{0,300}foo){3}` on a log of 10 MB, is reproduced first.
- [ ] New functions, the nearest match from an offset in a direction with a count, and
      the matches within a range, equal what the full list gives: a property test
      over LF, CRLF, lone CR and no end of the last line, patterns, origins,
      directions, counts.
- [ ] A flag to stop is looked at between matches and between pieces of whole lines.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-text. **Split roles** (P100).
* **Points:** 5. **Model:** sonnet (writer), opus (implementer). Before 0.2.0.
