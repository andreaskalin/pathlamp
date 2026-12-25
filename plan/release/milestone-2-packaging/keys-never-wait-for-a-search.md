# Keys never wait for a search

As a reader who types a pattern
I want each key answered at once
so that no pattern and no file can freeze the viewer.

## Refinement

* Shared design: [search-does-not-freeze](search-does-not-freeze.md).
* The largest risk is a reload while a search is typed: `over_reload`
  (`crates/pathlamp-tui/src/search_mode.rs`) reads the new match in the same turn.
* The wait is a setting of the session: no limit by default, 8 ms in the viewer and
  in `serve`, so that existing tests stay as they are. Tests hold a search by a hook,
  as `hold_formatting` does.

## Acceptance criteria

- [x] With a search held: a key typed is drawn, Escape works, and Enter and then `n`
      end as if the search were instant. The table in search-does-not-freeze holds.
- [x] A key typed in `name.*zzz|v` on one line of 1 MB is drawn within a frame in a
      release build (29 to 48 ms after search-only-what-is-shown).
- [x] Compiling a pattern is on the worker too. The text is shared, not copied.
- [x] The number of workers that cannot be stopped yet has a limit (4).
- [x] The cases of reload_while_typing pass with the search held as well.
- [x] A property test: random keys, reloads, closes and moves with random delays end
      in the state of an instant search. Stress before the merge.
- [x] Requests over the socket and `keys.feed` wait on the loop, as today.

## Execution notes

* **Crates:** pathlamp-text, pathlamp-core, pathlamp-tui. **Split roles** (P100).
* **Points:** 8. **Model:** sonnet (writer), opus (implementer). Before 0.2.0; after search-only-what-is-shown.

## Test writer's notes

* **Stubs** (`pathlamp-core`, `session.rs`): `Session::hold_search` (the hook is
  dropped), `set_search_wait` (does nothing) and, one more than asked for,
  `search_busy` (false): whether an answer of the worker is still to come. The
  tests settle on it; without it they would have to guess when a late answer has
  arrived. It is false for a search given up, however long its worker runs.
* **Red** (`pathlamp-tui/tests`), almost all with "the search was not held: 0 came
  to the hook": `search_held` (the key, Escape, Ctrl-C, Enter and `n`),
  `search_held_changes` (reload, close, move), `search_held_workers` (compile on
  the worker; 4 stuck), `search_held_property`,
  `reload_while_typing_search_held` (the cases of `reload_while_typing` and
  `_pins`, the same files, held by the shared helpers).
* **Red for the time itself:** `a_pattern_that_is_long_to_compile_does_not_hold_the_turn`
  (the turn is the compile, 0.23 s of 0.23 s) and `search_held_key_cost` (1.1 s of
  1.1 s in a debug build; the bound is a quarter, a key without this search 32 ms).
* **Guards:** `search_held_requests` (socket line, batch, `keys.feed`) and
  `reload_while_typing_search_held_cases` (held over each reload only).
* **How far the red tests were tried:** with the premise switched off, on the code of
  today, the held reload cases all pass and the property harness passes 1,500
  cases (with the reference given the keys at once). The other sequences ran as
  far as their first assertion that needs a held search; what follows it has not
  run.
* **Not tested:** that the viewer and `serve` set 8 ms (the binary); that the text is
  shared and not copied; `text.search` and `search.filter_lines` on the worker;
  `N`, and a second Enter, while one waits; stress (before the merge).
* **Open, for the orchestrator:**
  * "searching…" is asked for on any row of the screen, and gone afterwards.
  * The close and 1005 tests have a request that waits **not block the loop** (the
    other client's `doc.close` or `nav.goto` must run). The guards allow both.
  * A new search starts while earlier ones are stuck, until 4 are: asked for.
  * Ctrl-C is bound in no profile's prompt today; it must end a search that runs.
    What it does with none is not asked. Escape on a waiting `n`: whether it also
    empties the marks, as `esc` does in the document, is not asked.
  * The held tests leave the message of a reload out of what they compare.
  * 1005 is asked for by its code only: the kind has no name yet.
  * What becomes of the keys behind a command that ended with 1005 or
    `search.document_closed`, and of the open prompt then, is not asked.

## Settled by the orchestrator after the tests (2026-12-24)

* **Requests wait on the loop here,** as the criterion says. Two tests had a waiting
  request let another client's close or move in: they were taken out, and are the first
  tests of requests-never-hold-the-viewer. In this story `search.document_closed` and 1005
  reach no client; a key that is overtaken says nothing.
* A request that needs the search a key has started (`search.accept`, `search.next`,
  `search.matches`) waits for it on the loop, and then does what it does today.
* "searching…" is on the status line, where messages are, and goes with the wait. While
  a pattern is only typed it is not shown.
* **A move or a close by another command, or Escape or Ctrl-C, drops the keys that wait**
  behind the one it ends: they were typed for another place. With Enter waiting, the
  prompt closes too and nothing is accepted or put in the history. While a pattern is
  only typed, a move wins and the prompt stays open.
* Ctrl-C in the prompt is Escape, as in `less` and vim, with a search running or not. In
  the document it ends a search that waits, and does otherwise what it does today.
* Escape on a waiting `n` ends the wait only; the marks stay until the next Escape.
* `N` waits as `n` does. A second Enter is one more key that waits.
* The message of a reload: as an instant search would have it, if that is simple;
  otherwise it is said in the notes.
* A search starts while earlier ones are stuck, up to 4; then the newest waits for the
  first to end, and those between are not run.
* `text.search` and `search.filter_lines` stay on the loop here: they are requests.

## Implementer's notes

* **Who owns what.** `Searcher` (`pathlamp-core`, `searcher.rs`), in the state of the
  open documents, has the workers, the hook and the wait. It is asked a `Question`: a
  text and what to find in it (the newest valid pattern's first match, a step, the
  matches of a range). A question says all its answer depends on, so an answer is told
  from a late one by it. One is wanted at a time; the text is an `Arc` now
  (`TextStore`), so a clone is no copy.
* **The search in progress** has the patterns typed since its last answer and whether
  its match is of an earlier text (`commands/open/searching.rs`). The worker takes the
  newest pattern that compiles: `foo` and then `foo(` give the match of `foo`, also
  when `foo` was never answered.
* **A key** whose command needs an answer is put back by an error of its own, before it
  changes anything, and the main loop runs it again (`runtime.rs`). The keys and pastes
  after it wait in the loop. This holds for eight commands (`PUT_BACK` in
  `commands/keys.rs`); any other command that runs one of them waits on the loop.
* **A reload while a line is typed:** the session has the new text at once, the view
  keeps the old one until the match is known, and then follows both in one turn. So
  `over_reload` is as it was.
* **The wait** is 8 ms for a turn, not for a key: ten keys in one turn wait 8 ms
  together. The worker wakes the loop only when it does not wait.
* **Release build**, 120 by 40 in a pseudo terminal, from the key to the first bytes of
  the frame, before and after. One line of 1 MB, `|` typed after `name.*zzz`: not
  within 1.5 s (Escape and `q` not within 8 s more) and 9 ms; Escape and `q` work at once
  beside the stuck worker. The `v` after it: 9 ms, its marks 0.8 s later. `\w{250}`
  on a log of 10 MB: 65 to 70 and 9 ms. `.` and `needle` there: 4.0 and 4.5 ms, 3.9 and
  4.5 ms, which is within the noise.
* **The property test** had two faults of its own, put right by the orchestrator: an
  Escape on a waiting `n` was given to the reference too, and an Enter was taken to wait
  also with its match known. It found a real fault (the search's own move over a reload
  was taken for another command's), which `search_held_orders` has now.
* **Unit tests changed with the shape:** `Session::start` and `update` of
  `pathlamp-search` are helpers of its tests now, and those of `open.rs` build the search
  by hand.
* **The emacs profile** has no `ctrl-c` in the prompt: two tests of that profile
  forbid it. There it ends a search that a key waits for, and Escape does the rest.
* **Not handled, or not the same:**
  * Of patterns typed faster than they are answered only the last is shown, so
    with the match off the screen the top line can be another than with every match shown
    on the way.
  * A request for `session.info` or `view.render` while a typed pattern is searched
    for by a key gets the place before the match.
  * A request that needs the match a key has started, and gets it on the loop, runs
    before the view has followed that match.
  * `search.filter_lines` and `text.search` run on the loop, also by a key.
  * The message of a reload is not shown while "searching…" is, and comes with the
    new text where the view keeps the old one for a while.
  * After a search that failed (a panic, no thread) the marks of these rows stay away
    until the rows, the text or the pattern are others.
* **With marks-of-a-chopped-long-line** (merged 2026-12-24): the question for the
  matches shown has all the ranges on the screen, and its answer is told by all of them.
  `v` asks a question of its own (`What::Starting`) and waits as `n` does. Far into a line
  of 1 MB after `name.*zzz|v`: 0.85 s before and 9 ms in a debug build, 95 ms before in a
  release build. While the view keeps the text from before a reload, a resize leaves the
  marks as they are: the rows it adds get theirs with the new text.
* **Without a thread** from the system a question waits for a worker that runs; with
  none it is answered as failed, not on the spot: that could hold the keys for hours,
  and the key can be pressed again.
* **After the review.** (1) A question about a text that has grown at its end
  (`TextStore::extends`) becomes one about the new text, and the worker goes on
  (`Searcher::grow`); a pattern typed and not answered is not asked for anew. A request
  that needs an answer of its own asks again. (2) Gestures queue with the keys. (3) and
  (5) Around a command of another client the loop compares the client's cursor and the
  number of the open prompt (`FrontEnd::cursor`, `prompt`). (4) What the first command of
  a key moved is the key's own. Tests: `search_held_grows`, `search_held_mouse`,
  `search_held_others`, and one in `search_held_orders`.
  * After an answer in the text there was, a match that the added text has is found by
    the next reload or key, not by itself.
  * The marks of a slow pattern come when the text has stopped growing for as long as
    they take, while a search is in progress; after Enter a reload takes them off, as before.
  * A view moved by the lines of a user command's program, without a jump, does not end
    the wait; a jump does. A command that lays the view out anew (`view.wrap`) can, with
    the cursor in another row of its line.
* **The 8 ms** are tested on the binary (`viewer.rs`, `serve.rs`) by patterns that take
  hours, so not by a time: without the setting both hang.

## Review (opus, 2026-12-24), and what was settled

About 10,000 random cases (200,000 keys, 80,000 of which had to wait), 60 scripted ones
and the binary. The worker, its locks and late answers were found right. To be mended before
the merge, each with a red test:

1. **A document that keeps growing starves the search:** every reload asked again from
   nothing, so with a line every 50 ms on standard input a slow search never ended, and the
   keys behind it, `q` too, never ran. Settled: a reload that only adds text at the end
   lets the search that runs go on, and its answer counts as that of the moment the key
   was pressed, "no match" as well; then the view follows the reload. Marks get theirs
   with the new text. A reload that changes the text starts it again, as before.
2. **The mouse overtook a key that waits.** A click, a drag and the wheel wait behind it,
   in their order. While a pattern is only typed they run at once.
3. **A move of the view by another client** (`view.cursor`, `view.goto`, `keys.feed`) wins
   as `nav.goto` does.
4. **One key bound to two commands that wait** lost the second and the keys behind it: the
   key's own move was taken for another command's.
5. **An Enter that waits belongs to its prompt:** another command that closes the prompt or
   opens another ends the wait, as a move does.

Left as limits: a `v` that waits over a reload that changes the text begins without the
marks the reload took; a file rewritten, not added to, faster than it can be searched
starves the search until Escape.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 19 of 19; full `xtask ci` passed on
f7e423ab and, with the day's `main` merged in, on c8c9ed64. Stress, pinned to one CPU: 9 of
12 rounds passed. The three others: a time comparison disturbed for a moment
(`search_at_start_budget`, the same without this branch; it compares the fastest of five now),
a test program deleted by a clean-up, and a full disk.
