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

**`input/mod.rs`** (20 of the first run; 2026-12-31; no fault of pathlamp):

* Equivalent: 176, the guard with false, on Unix (the signal is never unsupported there; on Windows the tests of `console_input` should catch it, not run); 351, the guard with false (input may be gone between the wait and the read, which then blocks where a signal can reach it; but the handlers are installed with `SA_RESTART`, so the read is begun again and is never told as interrupted).
* Caught by a test that was there: 290, twice (`pause_waits_for_a_running_reader_to_acknowledge_and_not_for_one_that_is_not_running`); 297, 298 and 401 (the change itself hangs `pause`, and the three unit tests of it).
* Tested now: 123 and 361 (`keys_are_dropped_while_that_is_asked_for_and_not_after`); 176, the guard with true and `!=` (`a_reader_that_cannot_listen_for_resizes_is_an_error`, Linux only); 251 (`a_reader_waits_without_limit_for_a_key_and_a_while_for_the_rest_of_one`); 337, three changes (`a_wait_that_a_signal_breaks_off_is_begun_again`, `a_wait_that_fails_is_told_and_not_tried_for_ever`, Linux only); 379 twice, 384 and 386 (`quiesce_waits_until_the_terminal_has_been_quiet_for_a_moment`); 417 (`what_was_typed_and_not_read_is_thrown_away`).

With this the 51 of the first six parts are settled. Left: the 8 parts, and the run over what changed since.
