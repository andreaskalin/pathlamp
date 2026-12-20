# Panes, reloads and a narrow screen do not end the program

As a reader
I want no order of panes, reloads and formats to end pathlamp
so that I do not lose my place and my session.

## Refinement

* **Found 2026-12-20** by the review of reload-while-typing: 116 of 2400
  random runs with panes and reloads panic in a debug build, the same on
  `main`:
  * an index out of range at `crates/pathlamp-tui/src/window.rs`, about line
    854 (81 runs); one case had a JSON file shown formatted, then the help
    and the directory pane;
  * `size.width - left` overflows at `crates/pathlamp-tui/src/view.rs`, about
    line 2462 (30 runs); one case was a screen of 33 columns when `-` opened
    the directory pane;
  * the assertion in `crates/pathlamp-core/src/commands/open.rs`, about line
    484 (5 runs): history-pane-stale-entry.
* No minimal steps yet. The index out of range ends a release build too; what
  the overflow does there is not known.

## Acceptance criteria

- [ ] Minimal steps for the first two, each a test that fails before its fix.
- [ ] A property over panes, the help, resizes down to 1 column, reloads and
      `view.format` never panics, in 2000 cases.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  reload-while-typing and history-pane-stale-entry.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).
