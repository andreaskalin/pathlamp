# Keeping the place

As a reader
I want my position in a document to be found again after a reload,
by exact offset, then text, then heading, then line
so that a file changing underneath me never throws me back to the
top.

## Refinement

* Re-anchoring order, exactly as given in the milestone design
  notes: (1) the exact offset, if the text immediately surrounding
  it is unchanged; (2) the anchor's stored text snippet, matched
  against the new revision; (3) the nearest surviving heading's
  slug; (4) the nearest line number, as a last resort.
* Operates on `Location`'s `anchor` field — "the nearest heading's
  slug and a short text snippet" from the document model — which the
  `reload` story's new revision now needs applied. `reload` only
  produces the new revision; this story is what consumes the anchor
  on top of it.
* Stage 1 ("surrounding text unchanged") is a cheap direct
  comparison: a window of source text immediately before and after
  the old offset still matches the new revision at the same offset,
  checked before falling back to snippet search.
* Stage 2 (snippet search) looks for the anchor's stored text
  snippet in the new revision. An ambiguous match — the snippet
  appears more than once — falls through to stage 3 rather than
  guessing which occurrence is right.
* The function lives in `codeless-nav`, beside `Location`, and works
  on the model only: text, source ranges and heading slugs. It is
  therefore the same for markdown, source files and any later kind of
  document. History entries, marks and the current view position all
  call it after a reload.

## Acceptance criteria

- [ ] Inserting lines above an anchored position, with the anchor's
      own text unchanged, re-anchors to the same text at its new
      offset.
- [ ] Property test: for a corpus of (document, edit) pairs where the
      edit is away from the anchor, re-anchoring lands on the same
      text as before the edit.
- [ ] When the anchored text has been deleted but its nearest heading
      survives, re-anchoring falls back to that heading's location.
- [ ] When the anchor's snippet appears twice in the new revision,
      re-anchoring does not pick either match and falls back to the
      heading-slug stage.
- [ ] When neither the text nor a heading survives, re-anchoring
      falls back to the nearest surviving line number.

## Execution notes

* **Crates:** codeless-nav, codeless-model, codeless-text.
* **Commands:** none.
* **Depends on:** reload, markdown/milestone-1.
* **Model:** opus.
