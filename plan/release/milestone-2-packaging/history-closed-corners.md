# Back, Escape and marks go to a place that is there

As a reader
I want Back, Escape and marks to go to a place that is there
so that rare cases do not end the program or reopen a file I closed.

## Refinement

* **Found 2026-12-21** by the review of history-pane-stale-entry.
* **A link, older:** go to f1, then f2; close f1; replace f1 with a symbolic
  link to f3; `nav.back`: the `debug_assert_eq!` in `Open::step`
  (`crates/pathlamp-core/src/commands/open.rs`) ends a debug build, since the
  path is resolved to f3. What a release build does is not known.
* **The prompt, very rare:** f1, f2, `doc.close` (f1 shown), open `:`, a
  script runs `nav.goto` f3, Escape: goes to f2, the closed file, not to f1
  where the prompt was opened. The prompt remembers only the index in the
  history (`record_origin` in `crates/pathlamp-tui/src/prompt.rs`). Since
  history-pane-stale-entry.
* **Marks:** `mark.jump`, also to `'`, reads files only. After an ordinary
  jump and a `doc.close`, `'` can point at a closed directory (error 1003,
  "Is a directory"), the closed help (error 1001) or closed standard input,
  which is then read to its end and, by the code, stops the session while the
  producer is still open (not run). P103 settled the same for the history.
  `nav.goto path=-` after the close stops the session (run).
* **The prompt again:** closing the help or a results list by a script while
  `:` or the file finder is open renumbers the entries (P103), and the prompt
  keeps the old number: with nothing ahead Escape says "the history has no
  entry 2", with an entry ahead it goes there. `closed.rs` in pathlamp-tui
  renumbers the other places the view remembers.
* **The history pane** shows old lines after a reload of a file that is not
  shown moved them; probably older.

## Acceptance criteria

- [ ] Going to the entry of a file that has become a link never panics, and
      shows the file the link leads to at the entry's line.
- [ ] Escape from the prompt and the file finder goes to the place it was
      opened at, also after `doc.close`, with or without a jump, by a script.
- [ ] The open history pane lists what `nav.history` lists after any reload.

- [ ] `mark.jump` to a closed directory lists it again, and to a closed
      document that cannot be opened again says so at once; neither it nor `nav.goto`
      reads standard input again.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  history-pane-stale-entry.
* **Points:** 5. **Model:** sonnet (writer), opus (implementer).

## Test writer's notes (2026-12-22)

Tests are in `crates/pathlamp-core/tests/history_closed_corners.rs` and
`crates/pathlamp-tui/tests/history_closed_corners.rs`.

* **Link** (core): `back_to_the_entry_of_a_file_that_became_a_link_shows_the_file_it_leads_to`,
  `jumping_to_the_entry_of_a_file_that_became_a_link_shows_the_file_it_leads_to`
  (`nav.back` and `nav.jump`). Fail now: the `debug_assert_eq!` in
  `Open::step` panics (debug build). Release behaviour not tried.
* **Escape** (tui): `escape_from_the_{command_prompt,file_finder}_after_close_and_a_script_jump_goes_back_where_it_was_opened`
  fail: Escape goes to the closed `f2` entry, not `f1`.
  `escape_from_the_{command_prompt,file_finder}_after_a_script_closed_{the_help,a_results_list}_goes_back...`
  (four tests) fail with error 1001 "the history has no entry 5".
  Only the no-entry-ahead case; "an entry ahead, jumps to it" is not
  tested separately.
* **History pane** (tui): `the_open_history_pane_lists_what_nav_history_lists_after_a_reload_of_a_file_not_shown`
  fails: after `doc.reload` of a file not shown, `nav.history` lists
  `f2.txt:25`, the pane still lists `f2.txt:20`.
* **Marks** (core): `mark_jump_to_a_closed_directory_lists_it_again`
  fails (error 1003 "Is a directory"). Standard input:
  `mark_jump_to_closed_standard_input_is_an_error_at_once_and_reads_nothing`
  and `goto_standard_input_after_it_was_closed_is_an_error_and_the_session_goes_on`
  run in a child process with an open pipe and fail by hanging 20 s
  (killed), so each takes 20 s to fail.
* **Not red:** `mark_jump_to_the_closed_help_is_an_error_and_nothing_moves`
  passes already (error, nothing moves); it guards the criterion's help
  half. The message wording is not asserted anywhere.
