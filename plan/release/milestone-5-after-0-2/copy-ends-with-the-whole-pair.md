# A row copied by `V` ends with both quotes of its last pair

As a reader who copies a record of a CSV file
I want the whole field as it is written
so that what I paste is a CSV record.

## Refinement

* **Found 2026-12-26** by the property of further-rows-of-a-record; older than that story. In a file whose records
  are one source line each, a row selected with `V` whose text ends in a doubled quote (`""`) is copied with one
  quote of the pair: the end of the selection is the start of the last unit and one character, where since
  csv-breaks-and-quotes a unit is the whole pair.
* To look at: the same for the other units of more than one character: an entity (`&amp;`), a CR LF in a quoted
  field, and the end of a selection by character on one.

## Acceptance criteria

- [x] `V` and `v` with `y` on text that ends in `""`, `&amp;` and a quoted line break copy the unit whole.
- [x] The quotes around a field are in or out as they are now.

## Execution notes

* **Crates:** pathlamp-tui. One implementer, test-first, and a fresh reviewer (P129). After further-rows-of-a-record.
* **Points:** 1. **Model:** sonnet.

## Verified

Merged 2026-12-29 (732364e9d). Red proven: 06244946. `V` was mended by cb3a057f already (guards 63ac7f9e); `v`, the mouse and the record view end after the whole `""` or entity (`DocView::chars_between`). Fresh review: some 59,000 steps, 17,800 `sel.set`, 10,700 drags, 700 copies: no end inside a unit. Full `ci`: 14,240 passed, 0 failed.
