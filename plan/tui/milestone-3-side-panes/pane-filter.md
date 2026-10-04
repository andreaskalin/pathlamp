# Filter and find in panes

As a keyboard user
I want to filter and find within a pane's own list
so that a long table of contents or directory listing narrows to
what I am looking for without searching the document.

## Refinement

* `/` while a pane is focused searches the pane's own entries, not
  the document (design note: "`/` in a pane searches the pane, not
  the document") — unlike markless, where `/` always searches the
  document even when a pane has focus (`research/markless.md`,
  section 4: "No search in TOC / dir pane. `/` always searches the
  document").
* Distinguishes filter (narrows the visible list, persistent until
  cleared) from find (jumps to the next match, incremental), following
  yazi's split between `f` and `/`/`s`/`S` rather than conflating the
  two (`research/web-and-navigator-ux.md`, B1).
* Two commands, the same for every pane: `pane.filter text=…
  mode=substring|fuzzy` and `pane.find text=… direction=next|prev`.
  They act on the focused pane, or on the pane given by `name`.
* For the directory pane they call `dir.filter` and `dir.find`; the
  pane must have focus, since the directory is current only then
  (`docs/decisions.md`, P29), else error 1002 `pane.not_current`. For
  the table of contents, history and help panes they apply the generic
  list functions of `codeless-nav` to the pane's list (the crate table
  allows `codeless-tui` → `codeless-nav`). In the table of contents,
  which has no cursor (P28), find moves the document to the matching
  heading and filter keeps the selection on the nearest visible
  preceding heading. In the history pane find moves the pane cursor.
* In a pane, `f` opens the filter prompt (`prompt.open kind=filter`)
  and `/` the find prompt (`prompt.open kind=find`). The prompt is
  milestone 4's, so those bindings and their tests live there (the
  search-ui story); this story tests the two commands directly.
* `mode=fuzzy` is part of the signature but the fuzzy matcher is search
  3's: until then it returns an error, and only `substring` works.
* Clearing the filter (`esc`) restores the full list and returns the
  selection to the entry nearest where it was before filtering
  started.
* Filtering never changes the underlying `doc.outline` or the directory document
  result, only which entries the pane currently shows.
* Out of scope: fuzzy matching — this is a plain substring filter;
  `mode=fuzzy` is rejected. The
  fuzzy file and heading finders are milestone 7's project-wide
  feature, not a pane-local one.

## Acceptance criteria

- [x] With the dir pane focused, `dispatch("pane.filter",
      {text:"arch"})` calls `dir.filter` and narrows the rendered
      listing to matching entries only.
- [x] With the toc pane focused, `dispatch("pane.filter",
      {text:"risk"})` narrows the rendered heading list to headings
      whose text contains the fragment, case-insensitively.
- [x] `dispatch("pane.find", {text:"doc", direction:"next"})` moves the
      pane's cursor to the next matching entry and leaves the list
      whole.
- [x] `pane.filter text=""` restores the full list, verified by
      comparing `view.render` before filtering and after clearing.
- [x] `pane.filter` with `mode=fuzzy` returns an error until search 3.
- [x] Filtering the dir pane does not change what `fs.list` or
      `doc.outline` return for the underlying directory or document,
      only the pane's rendered subset (the directory's listing through
      `fs.list`).

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** pane.filter, pane.find.
* **Depends on:** toc-pane, dir-pane, history-view; nav/milestone-3
  (`dir.filter`, `dir.find`, the generic list functions).
* **Model:** sonnet.
