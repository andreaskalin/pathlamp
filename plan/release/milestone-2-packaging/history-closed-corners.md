# Going back is right after a file became a link, and Escape after a close

As a reader
I want Back and Escape to go to a place that is there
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

## Acceptance criteria

- [ ] Going to the entry of a file that has become a link never panics, and
      shows the file the link leads to at the entry's line.
- [ ] Escape from the prompt goes to the place it was opened at, also after
      `doc.close` and a jump by a script.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  history-pane-stale-entry.
* **Points:** 2. **Model:** sonnet (writer), opus (implementer).
