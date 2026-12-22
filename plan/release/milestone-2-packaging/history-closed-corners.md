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

- [x] Going to the entry of a file that has become a link never panics, and
      shows the file the link leads to at the entry's line.
- [x] Escape from the prompt and the file finder goes to the place it was
      opened at, also after `doc.close`, with or without a jump, by a script.
- [x] The open history pane lists what `nav.history` lists after any reload.

- [x] `mark.jump` to a closed directory lists it again, and to a closed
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

## As built (2026-12-22)

* **A file that has become a link:** `Open::step` and `Open::jump_to`
  (`crates/pathlamp-core/src/commands/open.rs`) share `Open::arrive`, in
  place of the `debug_assert_eq!`. When the document read for the entry has
  another path than the entry (the link resolved), every history entry of
  the old path moves to the document's path, each at the start of its line,
  or the last line the file has. So Back shows the file the link leads to at
  the entry's line, and the history lists that file from then on.
* **Escape from the prompt and the finder:** the origin `record_origin`
  keeps (`crates/pathlamp-tui/src/prompt.rs`) has the session's location
  (from `session.info`) beside the history index. `prompt.abort` restores
  the view as before when the session is still at that entry and in that
  file; else it goes with `nav.jump` to the entry that has the location's
  file: the one it was at, or the one right after it, which is where a
  script's jump records a place left in another file than the entry (after
  `doc.close`). When neither is in that file (the document was closed and
  cannot be opened again), it leaves the session where the close put it,
  the place before. `closed.rs` calls `prompt::renumber_origin` with the
  new `nav.history`, which finds the entry again as `away.rs` does: the
  last up to its number with the same location, else the same file.
* **History pane after a reload:** a reload of a file not shown moves the
  lines of its entries but not the generation, so `view::follow` did not
  read the list again. `reload::refresh` now reads `nav.history` on any
  `doc.reloaded` while the pane is open, and `History::relist`
  (`crates/pathlamp-tui/src/history.rs`) takes the new lines, keeping the
  cursor and the filter when the entries are of the same files and the
  current one is the same, else lists afresh as `load` does.
* **Marks and standard input:** `mark.jump` lists a closed directory again
  (`dir::reopen`, as the history does) and jumps to the mark's line, or the
  last line of the listing. `Open` remembers that standard input was
  opened (`stdin_taken`); `load_stamped` in `commands/doc.rs`, which
  `nav.goto`, `mark.jump` and the history use, then refuses `-` when it is
  not open: error 1001 `doc.not_open`, "standard input was closed and
  cannot be read again", and nothing is read. `mark.jump` reports it, as a
  closed help or results list, as 1001 `mark.target_missing`. `doc.open
  path=-` with a stream open still shows what the stream has read, as
  before; without one it gets the same error.
* No command text changed. `mark.target_missing` is in the text of
  `mark.jump` already; `doc.not_open` is an existing kind (`doc.reload`),
  not named in the text of `nav.goto` or `doc.open`.
