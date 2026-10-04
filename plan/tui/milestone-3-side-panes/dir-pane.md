# Directory pane

As a reader
I want a directory pane that opens with the current file selected and
remembers where I came from
so that browsing sibling files and going back up never loses my
place.

## Refinement

* `pane.toggle name="dir"` opens and closes it identically to the toc
  pane (pane-framework). The model is `docs/decisions.md`, P29: **the
  directory is the session's current document exactly while the
  directory pane has focus**, and the pane is where the client draws
  it; the document area keeps showing the last file (the second
  `DocView` of two-document-views).
* Focusing the pane while a file is current dispatches `dir.up`, which
  from a file opens its directory with the cursor on the file
  (up-and-enter): the current file is selected the moment the pane
  opens — fixing markless, which opens on the first entry
  (`prompt.md`).
* Leaving the pane (`esc`, `pane.focus name=document`, closing it)
  while the directory is current dispatches `nav.goto` back to the
  area's file at its line, then `nav.update` with its top line: a jump,
  so history stays lossless and `nav.back` re-enters the listing with
  the pane focused. Never `doc.open`. With no file in the area (started
  on a directory), `pane.focus name=document` is error 1002 and closing
  the pane returns the directory to the area.
* In the `dir` context: `j`/`k`/arrows fall through to the document
  bindings and move the session cursor in the directory; `enter` and
  `l`/`right` are `dir.enter` (a file entry opens the file, and focus
  returns to the document); `h`/`left`/`backspace` are `dir.up`; `esc`
  is `pane.focus name=document`.
* An open but unfocused directory pane shows its last listing.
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
  listing; `dir.up` goes up.

## Acceptance criteria

- [ ] Opening the dir pane while viewing a file makes its directory
      current with the cursor on that file (`view.info`'s cursor;
      `nav.history` shows the jump), without extra input, while the
      document area still shows the file.
- [ ] From a subdirectory listing, `dir.up` returns to the parent with
      the subdirectory just left selected, not the first entry,
      verified against a fixture tree with at least three siblings.
- [ ] `enter` on a file entry (`dir.enter`) opens that document,
      pushes one `nav.history` entry and returns focus to the
      document, exercised through the dispatcher.
- [ ] `esc` in the pane returns to the file at its previous cursor
      line and top line; `nav.back` then re-enters the listing with the
      pane focused.
- [ ] Toggling hidden files (`dir.toggle_hidden`) changes the rendered
      listing to include or exclude dotfiles.
- [ ] `view.render` with the dir pane open and focused matches an
      insta snapshot for a fixture directory.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none new (uses pane.*, dir.up, dir.enter, dir.sort,
  dir.toggle_hidden, nav.goto, nav.update).
* **Depends on:** two-document-views; nav/milestone-3 (up-and-enter);
  core/milestone-2 (the view follows the session).
* **Model:** sonnet.
