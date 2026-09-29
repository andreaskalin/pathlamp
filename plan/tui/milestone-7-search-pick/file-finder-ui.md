# File finder

As a keyboard user
I want to open a file by typing a few characters of its name
so that I can jump to `docs/architecture.md` by typing `arch` instead
of navigating the directory tree.

## Refinement

* `prompt.open kind=files` reuses the command prompt's
  machinery from `tui/milestone-4` (`prompt.edit` for typing,
  `prompt.accept`/`prompt.abort` for opening or cancelling) rather than
  a new overlay; this story adds a candidate list rendered beneath the
  prompt and up/down movement within it.
* Each `prompt.edit` while this prompt is open calls `search.files
  pattern=<current text>` (`search/milestone-3`, already catalogued,
  "incremental; as a job over the walked list") and replaces the
  candidate list with the result, ordered by score, best first.
* Matched characters are highlighted in each candidate using the match
  positions `search.files` returns, so the reader can see why a result
  scored where it did, the same courtesy fzf and Vimium give
  (`research/web-and-navigator-ux.md`, B2, B5).
* Up/down (or the equivalent `prompt.edit` motion actions bound to a
  "move selection" variant) move a selection cursor within the
  candidate list without touching the typed text; `prompt.accept` opens
  the selected candidate — `doc.open` at that path — rather than
  whatever was literally typed.
* An empty candidate list on `prompt.accept` is a no-op that keeps the
  prompt open, not an error — there is nothing to open yet.
* Out of scope: the walking, scoring and result cap themselves
  (`search/milestone-3`'s `fuzzy-matcher` and `file-finder` stories);
  this story is the prompt and the list only.

## Acceptance criteria

- [ ] `dispatch("prompt.open", {kind:"files"})` then
      `prompt.edit action=insert text="arch"` shows a candidate list
      that includes `docs/architecture.md`, ranked using
      `search.files`'s own scoring on the fixture tree.
- [ ] The rendered candidate for a match highlights exactly the
      character cells `search.files` reported as matched, checked
      against an insta snapshot.
- [ ] Moving the selection down and then `prompt.accept` opens the
      second-ranked candidate, not the first, verified via `doc.info`.
- [ ] `prompt.abort` while the finder is open leaves the previously
      open document and view unchanged, matching the command prompt's
      own restore guarantee.
- [ ] `prompt.accept` with an empty candidate list (no matches for the
      typed text) leaves the prompt open and `doc.info` unchanged.

## Execution notes

* **Crates:** codeless-core (prompt.open extended with
  kind=files; wiring to search.files), codeless-tui (candidate
  list rendering and selection).
* **Commands:** none new (prompt.open/edit/accept/abort extended;
  calls search.files).
* **Depends on:** tui/milestone-4 (command-prompt, line-editor);
  search/milestone-3 (fuzzy-matcher, file-finder).
* **Model:** sonnet.
