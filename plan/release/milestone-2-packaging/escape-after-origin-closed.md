# Escape does not open a file again that was closed

As a reader
I want Escape to leave the prompt and nothing more
so that a file someone closed stays closed.

## Refinement

* **Decided (P106, 2026-12-23).** At f5, open `:`, a script runs
  `doc.close f5`, Escape: today f5 is opened again at its line.
* `prompt.abort` in `crates/pathlamp-tui/src/prompt.rs`: it goes to the held
  history entry (history-corners-review). It may go there only when the
  document the prompt was opened in is still open.
* A document closed and opened again meanwhile is open: Escape goes back.
* Tests of history-closed-corners and history-corners-review may pin the old
  behaviour for a file: the writer changes those, with this story named.

## Acceptance criteria

- [x] After the steps above Escape leaves the place shown as it is, in the
      command prompt and the file finder. The history is as before the
      Escape: f5's entry stays and Back reaches it as after any close.
- [x] The same when a script closed the file and then jumped elsewhere.
- [x] With the file still open, Escape goes back to where the prompt was
      opened, also after a script's jump.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

## Settled by the orchestrator (2026-12-23)

* "`nav.back` opens f5 at its line" was wrong: after a close the history is
  still at f5's entry (P102, P103), so the first Back goes to the entry
  before it, with or without a prompt. Escape changes nothing in it.
* A directory is a document as a file is: closed, Escape stays.
* Help closed and opened again under the prompt: stays where it is, as today.

## Test writer's notes (2026-12-23)

Tests are in `crates/pathlamp-tui/tests/escape_after_origin_closed.rs`, for
the command prompt, the file finder and the heading finder (which shares
their way back).

* **Red (21):** closed; then a script's jump; then a script's `nav.back`;
  closed while the history is at another closed file's entry; the only
  document, with and without history; a directory. Each opens it again today.
* **Guards:** open, with and without a jump; closed and opened again; the
  help and a results list closed; a results list replaced; the search
  prompt. With the file opened again, Escape goes to the entry held.
* **A directory is a document:** closed, it is not listed again, as a file
  is not opened (the Refinement says "document"; P106 says "file").
* **Help and results lists** leave the history when closed (P103), so there
  is nothing to go back to and the place shown stays. Already so.
* **The only document:** nothing open and no location, before and after.
* **`nav.back` does not open f5 right after Escape** in the case without a
  jump: the history is still at f5's entry, and `nav.back` goes to the one
  before (f4:40) without overwriting it (P102). Escape adds no entry, so the
  test reaches f5 by Back after one jump on from the place shown (two steps
  back). The first criterion's wording is left for the orchestrator.
* **Not tested:** the help closed and opened again under the prompt. It
  counts as open, but its old entry has left the history (P103); today the
  help stays as the script left it.
* **Old tests changed:** none. With a throwaway version of the rule every
  test of pathlamp-tui passed.
* The text of `prompt.abort` (in `prompt.rs`) says it puts the location
  back; it needs the exception.

**Verified (orchestrator, 2026-12-23):** `xtask red` 1 of 1 (21 tests); full
`xtask ci` passed. The acceptance tests are unchanged by the implementer; the
diff was read by the orchestrator: one check in `prompt.abort`, whether
`doc.list` has the document the prompt was opened in.
