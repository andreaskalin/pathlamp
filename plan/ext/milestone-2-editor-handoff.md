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
* **The editor's argument.** `$VISUAL` and `$EDITOR` may hold
  arguments (`code --wait`, `emacsclient -t`): the value is split into
  words, the first word is the program, and the lookup is keyed by its
  basename, with a Windows executable extension (`.exe`, `.cmd`,
  `.bat`) removed, so `code.cmd` and `notepad++.exe` find their rows.
  The table covers the editors a terminal user is likely to
  have, on Linux and macOS, with their line-and-column forms as far as
  each supports them: `vi`, `vim`, `nvim`, `hx`, `emacs`,
  `emacsclient`, `nano`, `pico`, `micro`, `kak`, `joe`, `mcedit`, and
  the GUI editors `code`, `cursor`, `windsurf`, `zed`, `subl` and
  `notepad++`, which cost a row each and are a common `$EDITOR` on
  macOS and Windows. A GUI editor returns at once unless told to wait
  (`code --wait`, `subl -w`, `notepad++ -multiInst`); the flag belongs
  in the reader's `$EDITOR`, and the documentation says so per editor. **An editor not in the table
  gets `+LINE`**, as less has passed to any editor for decades through
  `LESSEDIT`'s default; nearly every terminal editor accepts it, so the
  unknown case is positioned, not bare. Both the line and the column
  come from `CODELESS_LINE` and `CODELESS_COL`; an editor whose form
  takes no column gets the line alone. On macOS since 13 `nano` is a
  symlink to pico, which takes `+LINE` but no column, so the `nano`
  row must work with pico behind the name. `notepad` takes no position
  at all and would read `+LINE` as a file name, so it has a row that
  says "no position": the one known exception to the `+LINE` fallback,
  and the reason the table can say so for an editor. (P54.)
* **The table is data.** `crates/codeless-ext/editors.toml`, embedded,
  with a user file `<config>/editors.toml` that replaces entries by
  name, in the pattern of P50's rule files; the documentation's editor
  table is generated from the shipped file. The `open-in-editor` story
  has the format.
* **Verified, not recalled.** The forms above are not established by
  this track's research and are verified against each editor's own
  documentation or `--help` as part of building the table (see the
  `open-in-editor` story); an entry that cannot be confirmed carries
  `verified = false`, which the documentation shows, rather than a
  guess.
* After return: reload and re-anchor, as in markdown/milestone-5. This
  milestone consumes that reload-and-re-anchor mechanism; it does not
  build it.
* Shipped as user commands, using the foreground mode built in
  ext/milestone-1's foreground-mode story.

## Notes

Adjustment reports, review findings and milestone-end results are in
[notes](milestone-2-editor-handoff/notes.md).

## Stories

* [x] [Open in the editor](milestone-2-editor-handoff/open-in-editor.md) — 7 pts
* [x] [Return and reload](milestone-2-editor-handoff/return-and-reload.md) — 2 pts
* [x] [Open with another program](milestone-2-editor-handoff/open-with.md) — 4 pts
* [x] [ext 2's surviving mutants](milestone-2-editor-handoff/ext-2-mutants.md) — 1 pt (milestone-end mutants, 2026-11-14)

Total: 14 pts (13 before the recount of 2026-12-13)
