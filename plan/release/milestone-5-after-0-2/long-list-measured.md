# Going to the end of a long list of results does not hold the viewer

As a reader of a list with very many results
I want `G` to answer at once
so that I can look at the last ones.

## Refinement

* **Found 2026-12-26** by wrap-off-in-results; older. A list of `search.filter_lines` with 100,000
  entries of some 90 characters, 80x24, release build: the first `view.goto target=bottom` takes
  2.1 s, the same text as a file 0.14 s. The next ones take nothing: the heights are kept. After
  `view.wrap` or a new width they are measured again.
* Each entry is laid out to be measured, since it breaks at words. Lines of a source or text file
  are measured without that (`wrapped_measure` in `crates/pathlamp-layout/src/heights.rs`), and since
  wrap-off-in-results so are entries that are not wrapped.
* Below a frame may not be possible for the first time at 100,000; a part for each turn of the main
  loop, or a job, is the other way.

## Acceptance criteria

- [ ] The first `G`, `view.wrap` and a resize at the bottom of such a list take a time near that of
      the text file, by a budget test in times a reference.
- [ ] The measured heights are those of the layout, for any text (property).

## Execution notes

* **Crates:** pathlamp-layout, perhaps pathlamp-tui. **Split roles** (P100). After
  wrap-off-in-results.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
