# Enter in the history pane after another file was opened goes to the entry chosen

As a reader
I want the history pane to go where it says
so that a file opened meanwhile does not end the program or show the wrong one.

## Refinement

* **Found 2026-12-20** by the review of pane-close-place; older, on `main`.
* Open the history pane, `doc.open` another file, press Enter: the
  `debug_assert_eq!` at `crates/pathlamp-core/src/commands/open.rs`, about
  line 484, fails and a debug build ends: `doc.open` adds no history entry,
  so the current entry is not of the current document. A release build has
  no such check; what it does then is not known.
* It ended 74 of 1500 random runs.

* **Decided 2026-12-20** (P102 in `docs/decisions.md`, Andreas: A):
  opening another document than the current one, by `doc.open` or
  `dir.open`, is a jump, with a history entry. Where the current location is
  in another file than the history's entry for another reason (`doc.close`
  of the current file), the entry is never overwritten.
* What a release build did: it stayed in the file opened, and the entry
  chosen was lost from the history, without a message.

## Acceptance criteria

- [x] In that case Enter goes to the entry the cursor is on, in a debug and
      a release build.
- [x] After `doc.open` or `dir.open` of another document `nav.back` returns
      to the place left, with its cursor and view, `nav.forward` to the
      document opened, and `nav.history` and the history pane list it.
      Opening the current document adds no entry.
- [x] After `doc.close` of the current file no entry is lost by `nav.back`,
      `nav.forward` or `nav.jump`.
- [x] A jump from a place in another file than the history's current entry
      (after `doc.close` of the current file, then any jump or open) records
      the place left as an entry of its own before the destination, so
      `nav.back` returns to it and the closed file's entry is kept behind it.
      (Orchestrator, 2026-12-20, following P102: Back returns to the place
      left. No test yet: the writer adds one, in pathlamp-nav for `push` and
      through dispatch, before the implementer starts.)
- [x] `doc.close` of a document with no file or directory to open again
      (standard input, the help, a results list, what a git command made)
      removes its entries from the history, whether it was current or not
      (P103): `nav.back` and `nav.forward` go on to the entries beside them,
      and Back never reads standard input again. Neighbours that are then at
      the same place are one entry. When the current entry is removed the
      one before it becomes the current one, or the first left; when it is
      in the document then shown, that is shown at the entry's place (second
      review: `help.open` at line 45, `doc.close` else showed line 1, and the
      next jump or Back lost line 45).
- [x] Going to the entry of a closed directory lists the directory again.
- [x] A property: opening, closing, jumping and going through the history in
      any order never breaks the assertion, and after going through the
      history the document shown is that of the entry gone to.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-nav, pathlamp-tui. **Split roles**
  (P100). The contract texts are changed by the orchestrator.
* **Points:** 5 (3 before P102). **Model:** sonnet (writer), opus
  (implementer).

## As built (2026-12-21)

* **The rule is in `HistoryStack`** (`crates/pathlamp-nav/src/lib.rs`): the
  current entry is rewritten with the location left only when both are in
  the same file. `push` otherwise appends the place left before the
  destination; `step` and `jump_to` leave the entry as it is. So the entry
  gone to is always the one listed, and the `debug_assert_eq!` in
  `Open::step` and `Open::jump_to` holds unchanged.
* **Opening is a jump in `Open::open`** (`commands/open.rs`), which
  `doc.open` and `dir.open` share: of another document than the current one
  it is `Open::jump` to the start, so it also sets the `'` mark. The first
  document of a session becomes the first entry by the same push;
  `Open::seed_history` is gone.
* For P102 nothing changed in pathlamp-tui: the history pane, and the way back from
  the directory pane and the help (`away.rs`), read `nav.history`.
* Going through the history from a place in another file than the current
  entry (after `doc.close`) does not record that place, as the text of
  `nav.back` says: `nav.forward` returns to the closed file's entry.
* **P103:** `Open::close` calls `HistoryStack::remove_path` for a document
  that is neither a file (`watch::has_file`) nor a directory, and then
  goes to the entry the history is at when that is in the document that
  becomes current.
* `nav.back`, `nav.forward` and `nav.jump` get the document of an entry
  back by one function, `entry_document` in `commands/nav.rs`: the open
  one, the file read, or the directory listed as `dir.open` lists it (not
  its tree or filter, which end with closing it). Its entries keep their
  line, or the last line the new listing has.
* **`crates/pathlamp-tui/src/closed.rs`** (new): closing a document that is
  not shown is no move, so the view did not follow. On `doc.closed` of a
  document that is no file it numbers anew what it keeps of the history:
  the place left for the help or the directory pane, the history a search
  is told from a jump by (`n` ended the cursor mode), and the open history
  pane, which listed the old entries.

## Review before the merge (2026-12-21): fix first

1500 random runs on the branch: no panic, no wrong place (`main` ended in 366
of 1500). One regression, and what it led to:

* **Back stuck at a closed document that cannot be opened again**: `help.open`,
  `doc.close`, `nav.goto` another file, Back twice: "cannot read `help:keys`"
  each time. The same with a results list and a directory; standard input
  still open stopped the session. Closing one that is not current did so on
  `main` too. Decided: P103, the two criteria above.
* Older or very rare, not of this story: a closed file replaced by a link to
  another file still ends a debug build at Back; Escape from the `:` prompt
  after `doc.close` and a script's jump goes to the closed file; with 1000
  entries the help and a closed directory listing the view may start two rows
  off.

Two details of the P103 tests were corrected by the orchestrator: an empty
history has index 0 (the schema of `nav.history`), and the test of standard
input opens it with a change poster, since `doc.open` else reads it to its end.

Tried on a release build on 2026-12-21 through the socket: Enter on each entry
of the history pane after `doc.open`, the help closed at line 45, and standard
input closed while its producer was still open.
