# Back, Escape and marks go to a place that is there

As a reader
I want Back, Escape and marks to go to a place that is there
so that rare cases do not end the program or reopen a file I closed.

## Refinement

* **Found 2026-12-21** by the review of history-pane-stale-entry.
* **A link, older:** go to f1, then f2; close f1; replace f1 with a symbolic
  link to f3; `nav.back`: the `debug_assert_eq!` in `Open::step`
  (`crates/pathlamp-core/src/commands/open.rs`) ends a debug build, since the
  path is resolved to f3. What a release build does is not known.
* **The prompt, very rare:** f1, f2, `doc.close` (f1 shown), open `:`, a
  script runs `nav.goto` f3, Escape: goes to f2, the closed file, not to f1
  where the prompt was opened. The prompt remembers only the index in the
  history (`record_origin` in `crates/pathlamp-tui/src/prompt.rs`). Since
  history-pane-stale-entry.
* **Marks:** `mark.jump`, also to `'`, reads files only. After an ordinary
  jump and a `doc.close`, `'` can point at a closed directory (error 1003,
  "Is a directory"), the closed help (error 1001) or closed standard input,
  which is then read to its end and, by the code, stops the session while the
  producer is still open (not run). P103 settled the same for the history.
  `nav.goto path=-` after the close stops the session (run).
* **The prompt again:** closing the help or a results list by a script while
  `:` or the file finder is open renumbers the entries (P103), and the prompt
  keeps the old number: with nothing ahead Escape says "the history has no
  entry 2", with an entry ahead it goes there. `closed.rs` in pathlamp-tui
  renumbers the other places the view remembers.
* **The history pane** shows old lines after a reload of a file that is not
  shown moved them; probably older.

## Acceptance criteria

- [ ] Going to the entry of a file that has become a link never panics, and
      shows the file the link leads to at the entry's line.
- [ ] Escape from the prompt and the file finder goes to the place it was
      opened at, also after `doc.close`, with or without a jump, by a script.
- [ ] The open history pane lists what `nav.history` lists after any reload.

- [ ] `mark.jump` to a closed directory lists it again, and to a closed
      document that cannot be opened again says so at once; neither it nor `nav.goto`
      reads standard input again.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  history-pane-stale-entry.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).
