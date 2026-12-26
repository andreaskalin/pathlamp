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

- [ ] A callers list asked for while the index is built is replaced by the complete one when the
      index is ready, without a key.
- [ ] A list with lines keeps the reader's line when it is filled in.
- [ ] A list the reader has left is not brought to the front.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). Reviewed before the merge (view).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
