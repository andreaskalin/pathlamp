# Matching

As a script author
I want to query the matches of a pattern in a file directly
so that I can find text without opening a search session.

## Refinement

* `text.search path=... pattern=... mode=plain|regex
  case=sensitive|insensitive|smart word=true|false` is the layer-1
  primitive: a pure query, no session, no state.
* Results are `Range`s (`{start, end}`, each a `Pos` with offset, line
  and col) over the file's `TextStore`, so they share position
  semantics with the rest of the model (`docs/architecture.md`,
  Positions).
* `mode=plain` treats the pattern literally: regex metacharacters such
  as `.` and `(` match themselves, never a pattern.
* `mode=regex` compiles the pattern with the `regex` crate (MIT OR
  Apache-2.0, `docs/architecture.md` stack table).
* Smart case is insensitive unless the pattern contains an upper-case
  letter; `word=true` anchors the match on word boundaries in both
  modes.
* An invalid `mode=regex` pattern returns error -32602 with
  `data.kind = "search.invalid_pattern"` and the byte offset of the
  fault.
* Out of scope: no session, no highlighting, no caching across calls —
  those are later stories in this milestone.

## Acceptance criteria

- [ ] `text.search path=fixtures/prose.txt pattern=markless` returns
      matches as `Range`s, each with offset, line and col at both
      ends.
- [ ] `case=smart` with pattern `Doc` matches only literal `Doc`;
      pattern `doc` matches both `doc` and `Doc`.
- [ ] `mode=regex pattern='('` returns error -32602 with
      `data.kind = "search.invalid_pattern"` and a byte offset.
- [ ] `word=true pattern=doc` does not match inside `docs`.
- [ ] Property test: for arbitrary text and a valid pattern, every
      reported match range, read back from the source text, satisfies
      the pattern under the given mode, case and word options.
- [ ] `codeless run text.search path=... pattern=... --json` (CLI /
      dispatcher level) returns the same matches as the in-process
      call.

## Execution notes

* **Crates:** codeless-search, codeless-text (TextStore, `Pos`,
  `Range`)
* **Commands:** `text.search` (new)
* **Depends on:** none
* **Model:** sonnet
