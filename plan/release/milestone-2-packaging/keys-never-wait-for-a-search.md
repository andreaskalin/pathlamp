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
