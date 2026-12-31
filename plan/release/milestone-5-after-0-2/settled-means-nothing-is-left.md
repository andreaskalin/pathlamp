# A test that waits for the drawings waits for the last one too

As a maintainer
I want the tests to go on only when no drawing is left to be made
so that a busy machine fails no test.

## Refinement

* **Found 2026-12-31** by the 0.3 session: `shown::several_stand_one_below_the_other_and_a_file_may_be_there_twice` (`crates/pathlamp-tui/tests/images/shown.rs`) failed once in a full run of pathlamp-tui, around the time of a red check; `green.png` was missing. It passed when run again.
* The second `red.png` stood at row 7, so the room of `green.png` was there and empty: its size was known and its picture had not come. A read that was given up would have left text and no room.
* **The likely cause, from reading; not yet made to happen:** `settle` in `tests/draw_common/mod.rs` ends after two looks in a row with no job under way. Images are decoded one to a job, and the next is begun in the turn that takes the last one's answer. When the job of `red.png` begins after the first look and ends before the second, both looks see none, the second look's turn begins the job of `green.png`, and `settle` is over. In the viewer the next frame has it: no fault of the viewer.
* The same loop is in `mathematics/viewer.rs`, `pictures/viewer.rs`, `written_common/mod.rs` and `source_colours_common/mod.rs`. `screen_of_pictures_budget.rs` knows of it already and counts the drawings made.
* A look is quiet only when no job is under way **and** no job is there that the look before did not have: by the ids of `job.list`, or what a helper has already.
* First make it happen: a pause of some 50 ms before the second look, for a try only. If the test does not fail then, the cause is another, and that is reported before anything is changed.

## Acceptance criteria

- [ ] With the pause the test named above fails without the change and passes with it; both runs are noted here. The pause is not committed.
- [ ] All five helpers count so, and their comments say why.
- [ ] The test programs that use them pass, with the pause and without.

## Execution notes

* **Crates:** pathlamp-tui, tests only (`cargo xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.
