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

## As built

* Classes in `ELEMENT_CLASSES`: `dir`, `dir.directory`, `dir.file`,
  `dir.hidden`, `dir.error`. `dir` and `dir.file` are plain (in
  `PLAIN_CLASSES`, no entry in the theme files; they resolve by the
  usual fallback to the text style).
* Mapping, in `crates/codeless-layout/src/directory.rs`, for a `line`
  block that has an `entry`: the name (the link span) is `dir.error`
  when the entry has an error, else `dir.hidden` when hidden (hidden
  wins over the role, so a hidden folder is dim, not bold), else
  `dir.directory` for a directory, else `dir.file` (a symlink too). The
  text after the name (the error message) is `dir.hidden`, dim; the
  indent stays `text`. The class `dir.error` styles the name of an
  entry that failed (red), since the five classes have no separate one.
* Colours: dark, folder bold bright-blue (the dark link blue); light,
  bold blue; `dir.hidden` bright-black in both; `dir.error` red.
* `Theme::resolve_run` gives a linked run of a `dir` class that class's
  style only. The test "a linked run is underlined whatever its class"
  skips the `dir` classes.
* An expanded folder's own line is now laid out before its children
  (the fallback laid out only the children of a block that had some).
* The expanded-folder fix has a layout test (`fallback.rs`, an entry
  with children has its own line first) and a screen test
  (`dir_classes.rs`, `dir.expand` then `view.render`); both fail with
  the fix switched off.
