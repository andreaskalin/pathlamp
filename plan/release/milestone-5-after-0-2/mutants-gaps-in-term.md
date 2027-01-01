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

- [x] The 8 parts left and the run over the changed lines are done, with their numbers here.
- [x] Each survivor and timeout is listed here: caught elsewhere, tested now, or equivalent and why.
- [x] A new run over the functions with new tests leaves only the equivalent ones, those that only another crate's tests catch, and three that cannot be tested without a change to the code.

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

With this the 51 of the first six parts are settled.

**Parts 6 to 13** (0b495dd45; 558 caught, 62 missed, 2 timeouts; settled 2027-01-01 against 4767a62db): of the 64, 13 caught by tests that were there, 46 tested now, 4 equivalent, 1 gone. Line numbers are those at 0b495dd45.

* **`suspend.rs`** (5): caught: 128 (`pathlamp --test suspend`, the refusal's message), 204 twice (`pathlamp --test answers_at_the_end`), 234 (`sigtstp_gets_the_terminal_before_another_turn_of_sending`). Tested now: 278 (`each_giving_back_counts_so_that_a_request_made_before_it_can_tell`, unit test).
* **`query.rs`** (5): caught: 757 with true (`picture_output`, signals) and with false (`answers_at_the_end`, by a `SIGTSTP`). Tested now: 693 and 699 (`a_session_that_asks_nothing_has_the_detected_capabilities_and_says_so`, `tests/query_process.rs`), 714 (the unit test of settling).
* **`input/decode.rs`** (47): equivalent: 215 twice (the search for the end of a paste starts earlier and finds the same); 407 `>` with `>=` (they differ only where nothing of the marker came after `ESC [`, and there skipping a CSI tail takes nothing); 860 (each modifier is a bit of its own, so `^` is `|`). Caught: 271 (`a_reader_waits_without_limit_for_a_key_and_a_while_for_the_rest_of_one`), 616 (`tests/input.rs` hangs). Tested now: in `tests/decoder_limits.rs` 68 and 619 twice (the longest string), 731 twice (the longest CSI), 179 twice, 201 twice and 372 twice (what is held), 240 (when a paste is cut), 295 twice (a paste's start given up on twice), 407 the four others (the digits of a CSI that began like a paste), 516 (a character split between reads), 660 and 665 (colour channels); in `tests/function_keys.rs` 590 to 594 (`ESC O` keys), 813 five changes (F1 to F4 as CSI), 817 (Shift-Tab with a parameter), 837 to 840 nine changes (function keys by number).
* **`pictures.rs`** (6): gone: 482 (the code is `Held::size_without` now, in the run over the changed lines). Caught: 336 (`a_command_longer_than_a_turn_is_written_in_one`), 537 and 538 (`the_bytes_are_those_of_the_plain_engine`, a property test, by its saved cases). Tested now: 514 (`what_was_shown_the_longest_ago_goes_first_when_there_is_no_room`; the property test finds it most times, not always), 550 (`a_frame_that_erases_the_screen_as_the_pause_ends_does_not_lengthen_it`).
* **`title.rs`** (1): caught: 41 (`any_file_name_gives_one_bounded_osc_2_with_no_control_character` hangs).

**The run over the changed lines** (4767a62db; 206 caught, 20 missed, 4 timeouts; settled 2027-01-01): of the 24, 4 caught by tests that were there, 17 tested now, 3 not testable without a change to the code. Line numbers are those at 4767a62db.

* **`lifecycle.rs`** (10): tested now: 266 and 283 twice (`a_wish_for_the_lock_is_seen_while_it_lives`), 396 (`a_sigterm_that_comes_while_a_sigtstp_gives_the_terminal_back_ends_the_process`, with the new fixture step `released-tstp`), 705 (`leaving_what_was_never_entered_does_not_wait_for_the_output`), 835 and 837 (the two limits of the end), 1069 and 1071 (`an_end_is_waited_for_all_the_time_before_the_terminal_is_taken`); the unit tests are in `lifecycle/end_tests.rs`. Not testable: 1200 (the output not taken is thrown away after a normal giving back in place of a forced one): it acts only for a session leader whose terminal has not taken the output, and with the Linux pseudo-terminal of the tests a test of it passed with the change too. It would need `end` to be given what throws away.
* **`suspend.rs`** (3): tested now: 279 (`a_sigcont_while_a_sigtstp_waits_for_an_answer_leaves_the_viewer_there`, in `pathlamp`'s `answers_at_the_end`). Not testable: 237 and 238 in `on_tstp`. What differs is a race (a stop during the end, or once more after a `SIGCONT`) or, for 238, that keys are dropped for up to half a second after a `SIGCONT` that came before its `SIGTSTP` was handled. It would need the three questions about the signals to be given to a function of their own.
* **`output.rs`** (2): tested now: 75 and 100 (unit tests).
* **`query.rs`** (2): caught: 850 (`pathlamp`'s tests of the cell size and the pictures after a suspend). Tested now: 778 (the unit test of settling).
* **`pictures.rs` and `pictures/held.rs`** (3): caught: `held.rs` 93 (`what_is_too_much_goes_once_it_is_not_shown_any_more` hangs). Tested now: 130 and 352, in `pictures/tests/edges.rs`.
* **`input/`** (4): caught: `mod.rs` 333 (`keys_after_a_cut_reply`), `decode.rs` 429 (`tests/input.rs`). Tested now: `decode.rs` 796 and 797 (`a_csi_i_or_o_with_a_parameter_is_no_focus_report`).

**Faults found** (not mended; each is a story of its own): the module comment of `input/decode.rs` says that nothing that starts as an escape sequence is typed, but

* a CSI sequence with more than 254 parameter bytes is dropped only up to there, and the rest comes out as keys: `ESC [`, 303 times `1`, `A` gives 49 keys `1` and one `A`;
* an OSC, DCS or APC string of more than 64 KiB that has not ended is dropped as far as it has come, and what follows is typed: `ESC ] 0`, 65 536 `x`, then `q` and BEL gives `q` and Ctrl-G.

**The last run** (47be8af2f, every function with a survivor of the two runs before; 2027-01-01): 328 caught, 14 missed, 12 timeouts. Of the 14, with the lines of that commit:

* Equivalent, as above: `decode.rs` 220 twice, 412 and 879; `pictures.rs` 326 (`frames` in `recover`).
* Caught by the tests of `pathlamp`, which this run does not start: `query.rs` 835 and 850, `suspend.rs` 129, 210 twice and 279.
* Not testable without a change to the code: `lifecycle.rs` 1200, `suspend.rs` 237 and 238.

The 12 timeouts are changes that make a loop, or a test that waits for a key, go on for ever: caught.
