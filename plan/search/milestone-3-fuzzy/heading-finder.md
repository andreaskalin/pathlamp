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

## Acceptance criteria

- [ ] `search.headings pattern=refine` on a document with a
      "Refinement" heading ranks it first.
- [ ] Each result's `positions`, read back from its heading text,
      spell out the query in order.
- [ ] `search.headings` on a source-file document (no outline) returns
      an empty list.
- [ ] `search.headings` with no document open returns an empty list,
      not an error.
- [ ] `codeless ctl doc.open path=... && codeless ctl search.headings
      pattern=...` (dispatcher / CLI level) returns the ranked heading
      list.

## Execution notes

* **Crates:** codeless-search (scoring), codeless-model (outline data,
  read in codeless-core)
* **Commands:** `search.headings` (new)
* **Depends on:** fuzzy-matcher
* **Model:** sonnet
