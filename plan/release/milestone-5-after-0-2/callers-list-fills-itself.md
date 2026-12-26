# A list made while the index is built fills itself in

As a reader who asks for callers just after opening a project
I want the list to be filled in when the index is ready
so that I do not have to ask again.

## Refinement

* **Found 2026-12-26** preparing code 3's demo; Andreas: it is to fill itself. In the viewer,
  `sym.callers name=dispatch` right after the start gives "no callers of dispatch yet (indexing)".
  The text stayed for the 20 seconds watched; asking again gave the whole list (201 lines).
* An answer that is there but not complete ends in "(indexing: there may be more callers)": the
  same fault, the same cure.
* **Settled by the orchestrator, 2026-12-26, against the code:** the viewer has the mechanism.
  `Asked` in `crates/pathlamp-tui/src/indexing.rs` notes a `sym.definition` or `sym.references` that a
  key asked while the index was built, and asks again when the job is done, unless the reader acted
  meanwhile. `sym.callers` and `sym.callees` are not in it, nor what is typed after `:`.
  * All four commands are asked again, whether a key or the `:` prompt asked. What `ctl` or a script
    asks is not: it gets its answer once, and `complete` says that there may be more.
  * The two texts that say so are "no references to NAME yet (indexing)" and the callers' and
    callees' "yet (indexing)"; one mechanism for both.
  * A list with lines keeps the reader's entry, found by its text and target, else the line; a list
    that the reader has left (another document, back, a pane with a list of its own) is made again
    without being shown, or not at all: whichever `sym.references` does today.
* **Settled after the tests, 2026-12-26:**
  * One rule for the four: while the list that was asked for is the document shown, it is filled in.
    Moving in it by any means (keys, wheel, a click that follows nothing, a search in it, a script)
    does not cancel; leaving it does. A followed definition in a file is as today: any act cancels.
  * With a prompt open over the list it is filled in when the prompt closes, if it is still shown.
  * `:sym.definition` of a name not found yet fails and leaves the prompt open with its message: not
    asked again, the line is there for Enter.
  * Callers and callees say "indexed: N callers" when filled in, as references do.
  * A job of a provider is not started a second time by the second asking.

## Acceptance criteria

- [x] A callers list asked for while the index is built is replaced by the complete one when the
      index is ready, without a key.
- [x] A list with lines keeps the reader's line when it is filled in.
- [x] A list the reader has left is not brought to the front.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). Reviewed before the merge (view).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-26)

* The session keeps the question of every list whose answer was not complete
  (`crates/pathlamp-core/src/commands/sym/fill.rs`); the viewer asks for it again when the job it waits
  for ends (`Session::fill_list`, not a command) and puts the answer in the list's place, one revision
  higher (`Open::refill`). Cursor, view, marks, history entries and a search stay on their entry.
* All four commands (`sym.definition`, `sym.references`, `sym.callers`, `sym.callees`), from a key or
  the `:` prompt. An open prompt delays the filling; only leaving the list cancels it. What a script
  asks is answered once.
* From the first review: a list is made again from the index of its own project only, which is
  indexed again when another's took its place; an index job started again is waited for; a provider
  whose job was cancelled has not answered, and the list does not say it is complete.
* Contracts: `docs/command-signatures.md` (the four rows; `sym.callers` now says all it returns) and a
  sentence in `docs/architecture.md`.
* Filed: empty-list-asks-its-project, history-pane-current-line.

**Verified** 2026-12-26 by the orchestrator: `xtask red` 7 of 7 and 1 of 1; two opus reviews with random
walks (one and two projects, providers); the full `ci` at `e0f091a2`, `main` later only in `plan/`. A first
run failed on one timing test alone (ansi-ratio-on-runners).
