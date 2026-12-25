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
  "- [x] > ```rust\n      > a rather long line of code\n      >\n      > \tx\u{1b}\n      > ```\n      >\n      > > - ```\n      > >   code line\n      > >   ```\n"
  ```

  Seed `cc 49974ca937085f1dc7adb8bad2c5db3106a43e67721230a1c78da34e671fd235`, to be put
  in `props.proptest-regressions` with the correction. A tab, then an escape character
  in the code: likely the tab's cells or the character's replacement.

* **Failed a second full run the same evening** (marks-of-a-chopped-long-line), shrunk to a
  simpler case without a tab or an escape character, so it is neither: 30 and 31 at
  width 1, `"- [x] > [!NOTE]\n      > > [!NOTE]\n      > > - ```\n      > >   code line\n      > >   ```\n"`,
  Unicode, mask `[false]`, seed
  `cc b8618db48f570649e3c5f0698f6a1c22da7c1d76a9a64c811860f7b1ab209a37`. Two full runs of
  a day lost: done early, before the publish rehearsal.

## Acceptance criteria

- [x] The case passes, the seed is kept, and 5,000 cases of the property pass.

## Execution notes

* **Crates:** pathlamp-layout. **Split roles** (P100).
* **Points:** 1. **Model:** opus.

## Implementer's notes

* **It is not a code block, and not one byte.** After the box of a task (`- [x] `) a `>`
  opens no quote, so each case is one paragraph; the later lines are indented too deep to
  open anything, and the fences are the backticks of an inline code span. The numbers that
  differ (30 and 31, 46 and 47) are layout lines: the last two `>`, a line each at width 1,
  both mapped to offset 72, the start of their source line, instead of 78 and 80.
* **The wrong side is the layout**, where it aligns shown text with its source
  (`crates/pathlamp-layout/src/inline.rs`). The parser's range and text are right, and so is
  the property, which is not changed: no source offset may be shown on two lines.
* **Cause.** The markers at the start of a span's later line are hidden, unless the shown
  text goes on with them. On the last line they were compared together with the blank the
  parser strips before the closing backticks, so `> >   ` did not match the shown `> >  `,
  and the alignment gave up. The width only makes it visible: the places were as wrong at 80.
* **Fix.** The source is read up to the stripped blank. Two siblings of the same cause, both
  from guessing by the source alone whether markers are shown: a shown `>` right before the
  backticks, and a span that shows only markers. The shown text decides now.
* **Screens** do not change: only the places of these characters do (cursor, selection,
  search marks).
* **Searched:** every code span over two lines or more of up to 6 pieces (space, `a`, `>`,
  line ending, wide character, tab; at 6 only those that start with a blank), one and three
  backticks, after 22 starts of quotes, lists, tasks, alerts and footnotes, whole and lazy
  lines, widths 1 to 5 and 80, Unicode and Ascii glyphs: 418,704 documents. With LF 7,934
  were wrong before and none is now.
* **Left, another cause: CRLF.** The same documents with CRLF: 9,094 wrong before, 3,086 now,
  none of them new. The parser strips a CRLF at the start of a code span as it does an LF
  (`crates/pathlamp-markdown/src/joined.rs`), but the layout still takes it for not stripped
  (`is_stripped`). Shortest: `` "- > x`\r\n      > `\r\n" ``, whose `>` maps to 16, not 14.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed, 2 of 2; full `xtask ci` passed
on 31a6bb74.
