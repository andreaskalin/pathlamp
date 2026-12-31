# The mutation test of pathlamp-term leaves no real gap

As a maintainer
I want a test for each behaviour of pathlamp-term that `cargo mutants` shows untested
so that a change to the terminal's handling cannot break it unseen.

## Refinement

* **Decided** (Andreas, 2026-12-31): pathlamp-term, pathlamp-platform, pathlamp-fs and pathlamp-text are run before 0.3. The other crates wait until after it (mutants-of-the-other-crates in release 6) and do not hold it.
* **The run so far** (0b495dd45, 14 parts, 6 done): 528 tried, 43 missed, 8 timeouts: `input/mod.rs` 20, `pictures.rs` 10, `lifecycle.rs` 8, `clipboard.rs` 5, `caps.rs` 4, `hyperlink.rs` 2, `panics.rs` and `frame.rs` 1 each. The 8 parts left take about 1 hour.
* Some 1,150 lines of the crate are changed or new in `main` since that commit (`lifecycle.rs`, `output.rs`, `query.rs`, `pictures.rs`, the input): after the 8 parts a second run, `--in-diff` with that change, on `main`. Survivors of the first run in lines that are gone fall away.
* **For each survivor:** first apply it by hand to `main` as it is and run the tests of pathlamp-core, pathlamp-tui and pathlamp that use the code; if one fails it is caught, and is noted without a new test. A real gap gets a test that fails with the mutant. An equivalent one is noted with one line of why. A survivor that shows a fault becomes a story of its own.
* **Order:** first what sanitises, what starts and ends programs, and what decides which file may be opened.
* The runs are started by the orchestrator: in the afternoon, one heavy run at a time over all sessions, never beside a stress run.

## Acceptance criteria

- [ ] The 8 parts left and the run over the changed lines are done, with their numbers here.
- [ ] Each survivor and timeout is listed here: caught elsewhere, tested now, or equivalent and why.
- [ ] A new run over the functions with new tests leaves only the equivalent ones.

## Execution notes

* **Crates:** pathlamp-term, tests only. A fault that is found is no part of this story.
* **Points:** 8 (some 100 survivors, a guess). Larger than that: stop and split by file. **Model:** sonnet.

## The survivors, one by one

**`lifecycle.rs`** (8 of the first run, line at 0b495dd45; 2026-12-31, all in the code of today, all tested now; no fault of pathlamp):

* 477 `&&` with `||` (`undo_to_take_again`): `a_continue_without_a_suspend_pops_no_title_where_none_was_pushed` (`tests/continued.rs`).
* 613 `limit_panic` with nothing: `a_panic_waits_as_long_as_it_was_told_for_a_frame_that_never_ends` (`tests/panic_in_a_frame.rs`).
* 840 and 845, five changes in `no_more_restoring`: `the_end_waits_a_while_and_not_for_ever_for_a_giving_back_under_way` (unit test).
* 947 `&&` with `||` (`hold_keys`): `holding_ends_neither_at_another_key_nor_at_the_quit_key_with_ctrl` (`tests/continued.rs`).

**`clipboard.rs`, `hyperlink.rs`, `caps.rs`, `pictures.rs`, `panics.rs`, `frame.rs`** (23 of the first run; 2026-12-31; no fault of pathlamp):

* Equivalent: `clipboard.rs` 104 (the shifted bytes never share a bit); `pictures.rs` 311, `frames` (it only orders what is held, and after `recover` nothing is).
* Caught by a test that was there: `clipboard.rs` 163, three changes (`pathlamp --test clip`), and 137 (`truncating_never_cuts_a_character_in_two` hangs); `hyperlink.rs` 212 and 216 (`hyperlink_target`, `hyperlink_windows` hang); `pictures.rs` 30, three changes, and 312 (`the_bytes_are_those_of_the_plain_engine`), 310 (`after_a_write_that_failed_the_next_turn_sends_the_picture_anew`); `frame.rs` 253 (six tests of `picture_output::ends`).
* Tested now: `caps.rs` 634 (`a_value_that_is_no_number_is_ignored`, with a "0"), 721 to 723 (`the_console_class_and_dumb_say_no_to_the_xterm_trio_from_the_environment`); `pictures.rs` 118 (`a_picture_is_shown_for_debugging_by_its_size_and_not_its_bytes`), 189 twice (`pictures_that_just_fill_the_store_are_both_kept`), 335 (`a_command_longer_than_a_turn_is_written_in_one`); `panics.rs` 40 (`a_backtrace_is_in_the_message_only_when_it_is_asked_for`).
