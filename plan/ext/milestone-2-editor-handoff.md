# Milestone 2 — Editor handoff

Goal: open the file being read in the reader's editor at the current
line, and be at the same place after returning. Editing stays a
handoff — codeless never writes a viewed file itself — but the handoff
should feel seamless: one key out, one quit back, no manual reload.

Phase: 4
Depends on: ext/milestone-1, markdown/milestone-5

Demo:

```
$ codeless ctl doc.open path=README.md
$ codeless ctl nav.goto path=README.md line=120
$ codeless ctl user.open_editor
```

`$EDITOR` (or `$VISUAL`, or the configured editor command) opens
`README.md` at line 120. The reader changes a line above 120 and quits.
codeless reloads the document and shows the new content at the same
text — the same key that opened the editor is what a later, key-bound
version of this demo presses, per the milestone design.

## Design notes (apply to all stories)

* Resolution order for the program to run: `$VISUAL`, then `$EDITOR`,
  then a configured editor command. None set is an error, naming which
  of the three the reader can set.
* Editors take the line in different ways. A small lookup table, keyed
  by the resolved program's basename, covers the common ones: `vi`,
  `vim`, `nvim`, `hx`, `emacs`, `nano`, `code`, `kak`, `micro`. An
  editor not in the table gets the file without a line argument. The
  exact line-argument syntax for each editor is not established by
  this track's research and is verified against each editor's own
  documentation as part of building the table (see the `open-in-editor`
  story's execution notes); an entry that cannot be confirmed is marked
  unverified in a code comment rather than guessed.
* After return: reload and re-anchor, as in markdown/milestone-5. This
  milestone consumes that reload-and-re-anchor mechanism; it does not
  build it.
* Shipped as user commands, using the foreground mode built in
  ext/milestone-1's filter-and-foreground story.

## Stories

* [ ] [Open in the editor](milestone-2-editor-handoff/open-in-editor.md) — 3 pts
* [ ] [Return and reload](milestone-2-editor-handoff/return-and-reload.md) — 2 pts
* [ ] [Open with another program](milestone-2-editor-handoff/open-with.md) — 3 pts

Total: 8 pts
