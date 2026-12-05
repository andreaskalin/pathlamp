# Colours for folders, files and hidden entries

As a reader
I want folders, files and hidden entries in their own styles, and no
underline on directory links
so that a listing reads as a tree, not a page of links.

## Refinement

* New theme classes `dir`, `dir.directory`, `dir.file`, `dir.hidden`,
  `dir.error` in `crates/codeless-theme/src/classes.rs` and both
  shipped themes: folders bold in the theme's blue, files the text
  colour, hidden and the error message dim, the error's name in the
  error colour. A user theme without them falls back by the usual
  resolution (`dir.file` -> `dir` -> the text style).
* Layout puts the class of the entry's role on its runs. A link run in
  a `dir.*` class takes the class's style only: no link colour, no
  underline. A directory shown in the document area gets the same.
* **Contract (the orchestrator, before dispatch):** the class list in
  `docs/` (the theme contract) gains the five classes.
* **Split roles:** none. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [ ] `view.render` of a directory document (document area) shows a
      folder's name bold in the theme's folder colour, a file plain, a
      dotfile dim, and no underlined cell.
- [ ] A theme file without `dir.*` classes still loads and draws.
- [ ] The theme lint (or class-list test) knows the five classes.

## Execution notes

* **Files:** `crates/codeless-theme` (classes, both themes),
  `crates/codeless-layout` (the run's class), `codeless-theme`'s
  `resolve_run`, tests.
* **Depends on:** dir-entry-roles.
