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
* To settle at the adjustment: which other lists say "yet (indexing)", and whether one mechanism
  serves them all.

## Acceptance criteria

- [ ] A callers list asked for while the index is built is replaced by the complete one when the
      index is ready, without a key.
- [ ] A list with lines keeps the reader's line when it is filled in.
- [ ] A list the reader has left is not brought to the front.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). Reviewed before the merge (view).
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
