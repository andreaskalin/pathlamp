# Every cell of a code block in nested quotes maps back at one column

As the maintainer
I want the layout's property tests to hold for every document
so that a red run means a new fault.

## Refinement

* **Found 2026-12-24** by a random case of `quotes_and_alerts_lay_out_exactly`
  (`crates/pathlamp-layout/tests/props.rs`) in a full run, older than that day's
  changes: at width 1 a cell and the source offset it shows do not agree by one byte
  (46 and 47). Shrunk to, with Unicode glyphs and mask `[false]`:

  ```
  "- [ ] > ```rust\n      > a rather long line of code\n      >\n      > \tx\u{1b}\n      > ```\n      >\n      > > - ```\n      > >   code line\n      > >   ```\n"
  ```

  Seed `cc 49974ca937085f1dc7adb8bad2c5db3106a43e67721230a1c78da34e671fd235`, to be put
  in `props.proptest-regressions` with the correction. A tab, then an escape character
  in the code: likely the tab's cells or the character's replacement.

* **Failed a second full run the same evening** (marks-of-a-chopped-long-line), shrunk to a
  simpler case without a tab or an escape character, so it is neither: 30 and 31 at
  width 1, `"- [ ] > [!NOTE]\n      > > [!NOTE]\n      > > - ```\n      > >   code line\n      > >   ```\n"`,
  Unicode, mask `[false]`, seed
  `cc b8618db48f570649e3c5f0698f6a1c22da7c1d76a9a64c811860f7b1ab209a37`. Two full runs of
  a day lost: done early, before the publish rehearsal.

## Acceptance criteria

- [ ] The case passes, the seed is kept, and 5,000 cases of the property pass.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 1. **Model:** opus.
