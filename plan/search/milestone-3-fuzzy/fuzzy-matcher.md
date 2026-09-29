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

## Acceptance criteria

- [ ] `fuzzy_match("arch", ["docs/architecture.md",
      "docs/command-api.md"])` ranks `docs/architecture.md` first.
- [ ] For every returned match, its `positions` indices, read back
      from the candidate string, are a strictly increasing sequence.
- [ ] Property test: for any query and candidate list, every match's
      `positions` spell out the query's characters, in order, as a
      subsequence of the candidate.
- [ ] An empty query returns every candidate, each with an empty
      `positions` list.
- [ ] A query containing a character absent from a candidate excludes
      that candidate from the results.

## Execution notes

* **Crates:** codeless-search
* **Commands:** none
* **Depends on:** none
* **Model:** sonnet
