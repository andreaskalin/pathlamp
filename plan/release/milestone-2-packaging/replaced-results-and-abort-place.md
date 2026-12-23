# Back to a replaced results list, and out of a search, go to a place that is there

As a reader
I want Back and Escape never to take me past the end of a document
so that I see something where I land.

## Refinement

* **Found 2026-12-23** by the review of history-corners-review; both older.
* **A results list replaced while it is shown.** `search.filter_lines row`,
  go to line 50, `search.filter_lines "row 7"`, `nav.back`: line 50 of a
  list of one line. `jump_derived` and then `jump` in
  `crates/pathlamp-core/src/commands/open.rs` write the place left into the
  history after the new list has been put in and its entries clamped.
* **`search.abort`** (`restore` in `commands/search.rs`) does not clamp: a
  search begun at line 55, the file closed, made two lines long and opened
  again, abort: line 55 of 2.
* history-corners-review has the shared clamp (`place_in`, `within`).

## Acceptance criteria

- [ ] After the steps above the place reached, and every history entry, is
      within its document.
- [ ] A random sequence of the core's navigation commands over files that
      change leaves no location or history entry outside its document
      (property).

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100). After
  history-corners-review.
* **Points:** 2. **Model:** sonnet.
