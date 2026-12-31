# A test that waits for the drawings waits for the last one too

As a maintainer
I want the tests to go on only when no drawing is left to be made
so that a busy machine fails no test.

## Refinement

* **Found 2026-12-31** by the 0.3 session: `shown::several_stand_one_below_the_other_and_a_file_may_be_there_twice` (`crates/pathlamp-tui/tests/images/shown.rs`) failed once in a full run of pathlamp-tui, around the time of a red check; `green.png` was missing. It passed when run again.
* The second `red.png` stood at row 7, so the room of `green.png` was there and empty: its size was known and its picture had not come. A read that was given up would have left text and no room.
* **The likely cause, from reading; not yet made to happen:** `settle` in `tests/draw_common/mod.rs` ends after two looks in a row with no job under way. Images are decoded one to a job, and the next is begun in the turn that takes the last one's answer. When the job of `red.png` begins after the first look and ends before the second, both looks see none, the second look's turn begins the job of `green.png`, and `settle` is over. In the viewer the next frame has it: no fault of the viewer.
* The same loop is in `mathematics/viewer.rs`, `pictures/viewer.rs`, `written_common/mod.rs` and `source_colours_common/mod.rs`. `screen_of_pictures_budget.rs` knows of it already and counts the drawings made.
* **Added 2026-12-31**, of the same kind, found and read by the 0.3 session: `window_tests::long_paragraph::jobs::the_last_come_when_another_document_was_shown_meanwhile` failed once in a `ci --affected` at a load of some 40 ("25, 36 wait"); alone it passed 300 of 300. `Long::finish` turns while drawings of the document **shown** are under way, here `other.md`; the job of the long paragraph is not waited for. If it ends later, going back rightly finds pictures that wait. To be made to happen by holding that job, not by load; then the test waits until no drawing job runs before it shuts the door.
* A look is quiet only when no job is under way **and** no job is there that the look before did not have: by the ids of `job.list`, or what a helper has already.
* First make it happen: a pause of some 50 ms before the second look, for a try only. If the test does not fail then, the cause is another, and that is reported before anything is changed.

## Acceptance criteria

- [x] With the pause the test named above fails without the change and passes with it; both runs are noted here. The pause is not committed.
- [x] The test of the long paragraph fails when its job is held until the other document is done, and passes with the change; both runs are noted here.
- [x] All five helpers count so, and their comments say why.
- [x] The test programs that use them pass, with the pause and without.

## Execution notes

* **Crates:** pathlamp-tui, tests only (`cargo xtask red --allow-none`).
* **Points:** 1. **Model:** sonnet.

## As built (2026-12-31)

* **Reproduced as the fault of the tests, not of the viewer.** The place is inside a turn of the main loop: the end of one job is applied and begins the next, which ends before `job.list` in the same turn is answered; its drawing is taken a turn later. A pause between the looks hides it. With 30 ms before each command is applied `green.png` was missing as in the failure; with the mend the test passed 6 of 6 there.
* The long paragraph: its held job has to end during the turn of `nav.back`, after the command has laid out the view. With 300 ms in the worker and 500 ms in that turn it failed ("60, 62 wait"); `Long::finish` now waits until no drawing job runs, and it passes.
* Eight helpers compare the ids of the jobs: the five named, and `mathematics_budget.rs`, `document_shared_guards.rs` and `mathematics/many.rs`, which were not made to fail first.
* **Left as they are**, with the same loop but other jobs than drawings: `list_fill_index.rs`, `outline_reload_guards.rs`, `links_reload_common/mod.rs` and `document_held_once.rs`. If one fails under load, look here first.
* **Verified:** the 88 programs that use the five helpers with and without the pause (680 tests), `ci --affected` at the merge with `main`. No behaviour changed, so no red commits.
