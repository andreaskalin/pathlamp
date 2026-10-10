# Search highlights do not follow to another document

As a reader
I want the highlights of a search to stay with the document I
searched
so that the next document does not show marks at meaningless places.

## Refinement

* Bug reported by the `help-readable` agent (2026-10-10):
  `search.matches` keeps the previous document's ranges after a
  jump. After a search, `help.open`, `nav.follow` or
  `search.filter_lines` shows the new document with highlights at
  the old document's offsets, until `esc` (`search.clear`).
* A search belongs to the document it ran in. Leaving the document
  hides its matches; coming back (`nav.back`) shows them again, and
  `n` continues there. In another document `n` with no search of its
  own does what it does today with no search.
* Whether the matches are kept per document or searched again on
  return is the implementer's choice; the offsets must be valid for
  the revision shown.

## Acceptance criteria

- [ ] After an accepted search, `nav.follow` to another document:
      `search.matches` is empty there and `view.render` shows no
      highlight.
- [ ] `nav.back` to the searched document shows its highlights again
      and `search.next` moves to the next match.
- [ ] The same holds for `help.open` and `search.filter_lines`.
- [ ] `search.clear` in the second document does not bring the
      first document's highlights back on return.

## Execution notes

* **Crates:** codeless-core (search state), codeless-tui
  (search_marks.rs) if the client caches ranges.
* **Commands:** search.matches (behaviour after a jump); no new one.
* **Depends on:** search/milestone-1, tui/milestone-4 search-ui.
* **Model:** sonnet.
