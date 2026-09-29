# Detection within budget

As a keyboard user
I want scrolling through a long document to stay smooth even with
implicit-link detection turned on
so that the feature never makes the viewer feel sluggish.

## Refinement

* Detection (`path-detection`, `line-suffixes`, `basename-resolution`)
  runs lazily: blocks currently visible to a client are scanned
  first, using the client-reported viewport
  (`docs/architecture.md`'s "viewport is client-owned" rule), per the
  milestone's "detection is lazy: visible blocks first" design note.
* Results are cached, keyed by the document's revision
  (`docs/architecture.md`'s document model). A document reload
  (revision change) invalidates the cache for that document.
  Scrolling back into an already-scanned range reuses the cache
  without re-verifying.
* A per-frame budget caps how many candidates are verified in one
  call, so detection never blocks the main loop for longer than a
  frame — the hard rule in `CLAUDE.md`. Once the budget is spent,
  the remaining blocks are detected on a subsequent call, not in the
  same one.
* This story does not add a new command; it changes how the existing
  `doc.links` computation (and whatever internally powers
  `implicit-path` detection) is scheduled, so it degrades gracefully
  on a large document.
* A full-document scan with no viewport given (`check=true`, or the
  milestone demo's plain `codeless run doc.links`) runs to completion
  unbudgeted, since there is no client frame to protect in that case.

## Acceptance criteria

- [ ] `doc.links` restricted to a given visible block range detects
      implicit links only within that range, scanning fewer blocks
      than an unrestricted call on the same document.
- [ ] Requesting the same visible range twice with no document change
      does not repeat filesystem verification (a cache hit, observed
      via a call counter in a test double).
- [ ] Reloading the document (revision change) invalidates the cache:
      a following request re-verifies candidates in the previously
      cached range.
- [ ] A synthetic document with more candidate blocks than the
      per-frame budget returns partial results from one call and the
      rest from a follow-up call, never exceeding the budget in
      either.
- [ ] `codeless run doc.links path=notes.md` (no viewport, the
      black-box case) still returns the full set of implicit links,
      unbudgeted, matching the milestone demo.

## Execution notes

* **Crates:** codeless-nav.
* **Commands:** doc.links (through the link provider).
* **Depends on:** path-detection, line-suffixes, basename-resolution.
* **Model:** sonnet.
