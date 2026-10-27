# Finder fixes found by the milestone-end mutants

As a reader
I want cancelling a finder to put me back where I was, and the finder
list to be as tall as it says
so that a finder never moves me by accident.

Found on 2026-10-27 while writing tests for tui 7's missed mutants
(tests only; production code was left alone).

## Refinement

* **Origin over a search prompt.** Open a finder (`prompt.open
  kind=files` or `kind=headings`) while a search prompt is open: the
  search is aborted and the view goes back to where the search started.
  `prompt.abort` of the finder should then leave the view there, the
  origin the finder recorded at its open (file-finder-ui: "the origin
  recorded at open is put back"). Today it jumps to the search's match
  (top 19 in the test that found it): the finder records the origin
  before the search's abort has put the view back.
* **The list's height.** `finder::rows(height)` is a third of the screen,
  1 to 10 (file-finder-ui), but the file-finder list draws one row
  fewer (height 12: 3 rows where `rows` says 4). Find out which is
  meant. If the drawing is wrong, fix it. If the extra row is
  deliberate (the prompt line counted in), say so in a comment and in
  file-finder-ui's text, and pin it with a test. Report which; a change
  of the documented rule is the orchestrator's.

## Acceptance criteria

- [ ] With a search prompt open after `/` and a match that scrolled the
      view, `prompt.open kind=files` then `prompt.abort` leaves `top`
      where it was before the `/` (and the same for `kind=headings`).
- [ ] The file-finder list's drawn rows equal `rows(height)` for
      heights 3, 12, 30 and 60, or the rule is corrected as above with
      a test.

## Execution notes

* **Crates:** codeless-tui (`prompt.rs`, `prompt/finder.rs`), tests.
* **Commands:** `prompt.open`, `prompt.abort` (behaviour only).
* **Depends on:** tui 7 merged.
* **Model:** sonnet.
* **Points:** 1.
