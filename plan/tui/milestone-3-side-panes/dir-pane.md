# Directory pane

As a reader
I want a directory pane that opens with the current file selected and
remembers where I came from
so that browsing sibling files and going back up never loses my
place.

## Refinement

* `pane.toggle name="dir"` opens and closes it identically to the toc
  pane (pane-framework). Content comes from the directory document
  `dir.open` returns, `dir.enter` and `dir.up`, plus the session's
  cursor and the per-directory cursor memory of `codeless-nav`
  (`nav/milestone-3`; decisions P1, P17) — this story draws that model,
  it does not implement cursor memory itself.
* The current file is selected the moment the directory pane opens,
  by opening the current file's containing directory and letting the
  already-implemented cursor memory select it — fixing markless, which
  opens on the first entry (`prompt.md`).
* Going up (`dir.up`) lands the selection on the directory just left,
  not the first entry — the other half of the same fix (`prompt.md`:
  "left arrow/h in dir view does not focus on the dir we just left,
  but rather the 1st file"). Per-directory cursor memory in
  `codeless-nav` is what makes this automatic once `dir.up` is called.
* Entering a directory or opening a file from the pane follows the
  same `nav.goto`/`nav.follow` path as any other navigation, so
  history and back/forward work from inside the directory pane too.
* Sort order and hidden-file visibility come from `dir.sort` and
  `dir.toggle_hidden`, not a hardcoded rule — unlike markless, which
  hides dotfiles unconditionally and sorts directories-first,
  case-insensitively, with no option (`research/markless.md`,
  section 4).
* Out of scope: filtering or typing to narrow the list (`pane-filter`)
  and a recursive tree — the directory pane is a flat per-directory
  listing with `..`, matching the nav track's model.

## Acceptance criteria

- [ ] Opening the dir pane while viewing a known file selects that
      file in the listing at once, without extra input.
- [ ] From a subdirectory listing, `dir.up` returns to the parent with
      the subdirectory just left selected, not the first entry,
      verified against a fixture tree with at least three siblings.
- [ ] Opening a file from the dir pane (`enter` on a selection) opens
      that document and records a `nav.history` entry, exercised
      through the dispatcher.
- [ ] Toggling hidden files (`dir.toggle_hidden`) changes the rendered
      listing to include or exclude dotfiles.
- [ ] `view.render` with the dir pane open and focused matches an
      insta snapshot for a fixture directory.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (uses pane.*, dir.open, dir.enter, dir.up,
  dir.sort, dir.toggle_hidden).
* **Depends on:** pane-framework; nav/milestone-3;
  core/milestone-2 (the view follows the session).
* **Model:** sonnet.
