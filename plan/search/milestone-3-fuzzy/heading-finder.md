# Finding headings

As a keyboard user
I want to jump to a heading in the current document by typing part of its text
so that I can reach a section without opening the full table of contents.

## Refinement

* `search.headings pattern=...` — new, owned by this track — fuzzy-
  matches the current document's outline headings by their text,
  scored by `fuzzy-matcher`.
* The `search.headings` command handler, in `codeless-core`, reads the
  open document's outline (`doc.outline`, markdown track) and extracts
  heading text strings; `codeless-search` itself only scores the given
  strings and never touches `Document`/`Block` types.
* Results: a ranked list of `{text, level, slug, location, score,
  positions}`, reusing the outline's existing heading locations — no
  new position computation.
* Scoped to the currently open document only; there is no cross-file
  variant of this command.
* No document open, or an open document with no outline (a source or
  plain-text file), returns an empty list, not an error.
* No job or cache is needed: the outline is already in memory and
  small, so this is a synchronous query, not a job.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.** `doc.outline` without `path`
  (`commands/doc.rs`) gives the current document's `headings[]`, each
  `level`, `slug`, `text`, `location {path, pos}` and, for a `source`
  document, `kind`, plus `complete`: for markdown from
  `codeless_markdown::outline`; for a `source` document its
  definitions as headings (P50), `complete: false` and no headings
  while its highlighting job is still extracting them; for a `text` or
  `table` document (`has_no_outline`) none, complete. With no document
  open it is an error (`current(...)`), which this command turns into
  an empty answer. A handler may dispatch another command through its
  `Context` (`search.recall` dispatches `search.tree`), so the outline
  is read by dispatching `doc.outline` and nothing of `Document` or
  `Block` is touched here, as the story asks. The matcher is
  `codeless_search::fuzzy::fuzzy_match` (fuzzy-matcher).
* **What the story got wrong.** "A source file has no outline" is
  stale since P50: a `source` document's definitions are its headings,
  so `search.headings` matches them, and carries `complete` as
  `doc.outline` does (milestone question 5). The empty list is for a
  `text` or `table` document and for no document open.
* **What changes.** `search.headings pattern=` in a new
  `commands/search_headings.rs`: dispatches `doc.outline` with no
  `path`; scores `headings[].text` with `fuzzy_match`; answers
  `{headings: [...], complete}`, each heading as `doc.outline` gave it
  with `score` and `positions` added (character indices into `text`),
  in rank order; the empty pattern gives every heading in document
  order with score 0 and no positions, so a client can list them
  before anything is typed. No job, no cache, no cap: an outline is
  small. Nothing new is sanitised: `text` is what `doc.outline` gives.
* **Files touched:** `crates/codeless-core/src/commands/search_headings.rs`
  (new), `commands/mod.rs`, the command lists in
  `crates/codeless-core/tests/commands.rs`, `tests/discover.rs` and
  `crates/codeless/tests/run.rs`, tests
  `crates/codeless-core/tests/search_headings.rs`.
* **Split roles:** none.
* **Points:** 2, unchanged.
* **Model:** sonnet.

## Acceptance criteria

- [x] `search.headings pattern=refine` on a markdown document whose
      headings include `Refinement`, `Acceptance criteria` and
      `Execution notes` ranks `Refinement` first, with its `level`,
      `slug` and `location` as `doc.outline` gives them, and `complete:
      true`.
- [x] Each heading's `positions`, read back from its `text` as
      character indices, spell out the pattern in order; the empty
      pattern lists every heading in document order with no positions.
- [x] On a `source` document whose highlighting has finished, the
      definitions are the candidates (`kind` kept); while it is still
      extracting, the answer is `complete: false` with no headings.
- [x] On a plain-text document, and with no document open,
      `search.headings pattern=x` is `{headings: [], complete: true}`,
      not an error.
- [x] Black box over the socket (a `codeless run` keeps no session for
      a later call): `codeless ctl doc.open path=...` then `codeless
      ctl search.headings pattern=...` against a headless server
      prints the ranked list.

## Execution notes

* **Crates:** codeless-search (scoring), codeless-core (the handler,
  reading `doc.outline`)
* **Commands:** `search.headings` (new)
* **Depends on:** fuzzy-matcher
* **Model:** sonnet

## As built

* `commands/search_headings.rs`: `search.headings pattern=` dispatches
  `doc.outline` (no `path`), scores each heading's `text` with
  `codeless_search::fuzzy::fuzzy_match`, and answers `{headings,
  complete}`: each heading as `doc.outline` gave it plus `score` and
  `positions`, best first, ties in document order. The empty pattern
  lists all in document order, score 0, no positions. Error kind
  `doc.no_current` becomes `{headings: [], complete: true}`; a `text`
  or `table` document is empty by `doc.outline` itself; a source
  document still extracting is `complete: false` with none.
* Tests: `crates/codeless-core/tests/search_headings.rs` (one per
  criterion, plus smart case) and `crates/codeless/tests/search_headings_ctl.rs`
  (black box: `ctl doc.open`, then `ctl search.headings`, headless
  server). The command lists in three test files gained the name.
* No deviation. The contract row needed no change.
