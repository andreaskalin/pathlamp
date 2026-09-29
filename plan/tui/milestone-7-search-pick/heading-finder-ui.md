# Heading finder

As a reader
I want to jump to a heading in the current document by typing part of
its text
so that I can reach a section of a long document without opening the
table of contents pane first.

## Refinement

* `prompt.open kind=headings` reuses exactly the prompt and
  candidate-list machinery `file-finder-ui` builds in this same
  milestone — typing, the ranked and highlighted candidate list,
  up/down selection — with `search.headings` (`search/milestone-3`,
  already catalogued) in place of `search.files`.
* `search.headings` matches over the current document's outline
  (`doc.outline`), not the project tree, so this finder needs no
  project walk and no job: it can answer from a single document's
  already-parsed headings.
* `prompt.accept` calls `view.goto target=heading` at the selected
  heading's location (a jump within the current document, pushing
  history like any other jump, `tui/milestone-1`'s `motions` story) —
  it does not open a different document.
* With no document open, or a document with no headings, the prompt
  still opens but shows an empty candidate list rather than refusing
  to open — consistent with the file finder's own empty-list handling.
* Out of scope: matching across every open document, or every document
  in the project — `search.headings`' own scope is the current
  document only (`search/milestone-3`).

## Acceptance criteria

- [ ] `dispatch("prompt.open", {kind:"headings"})` then
      `prompt.edit action=insert text="stances"` on a fixture whose
      outline includes "Design stances" shows it as a highlighted
      candidate, matching `search.headings`' reported positions.
- [ ] `prompt.accept` with a candidate selected moves the cursor to
      that heading's location, verified via `view.info`, and pushes a
      history entry.
- [ ] Opening the finder on a document with no headings shows an empty
      candidate list rather than a dispatcher error.
- [ ] `prompt.abort` leaves the reading position exactly where it was
      before the finder opened.
- [ ] `keys.feed` for the bound heading-finder key produces the same
      `prompt.open` call as the direct dispatch.

## Execution notes

* **Crates:** codeless-core (prompt.open extended with
  kind=headings; wiring to search.headings), codeless-tui
  (reuses file-finder-ui's candidate-list rendering).
* **Commands:** none new (prompt.open/edit/accept/abort extended;
  calls search.headings, view.goto target=heading).
* **Depends on:** file-finder-ui; search/milestone-3
  (heading-finder).
* **Model:** sonnet.
