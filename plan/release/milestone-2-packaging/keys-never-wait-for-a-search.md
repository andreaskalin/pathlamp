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

- [ ] With a search held: a key typed is drawn, Escape works, and Enter and then `n`
      end as if the search were instant. The table in search-does-not-freeze holds.
- [ ] A key typed in `name.*zzz|v` on one line of 1 MB is drawn within a frame in a
      release build (29 to 48 ms after search-only-what-is-shown).
- [ ] Compiling a pattern is on the worker too. The text is shared, not copied.
- [ ] The number of workers that cannot be stopped yet has a limit (4).
- [ ] The cases of reload_while_typing pass with the search held as well.
- [ ] A property test: random keys, reloads, closes and moves with random delays end
      in the state of an instant search. Stress before the merge.
- [ ] Requests over the socket and `keys.feed` wait on the loop, as today.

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
