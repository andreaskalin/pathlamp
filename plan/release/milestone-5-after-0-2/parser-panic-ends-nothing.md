# No markdown text can end pathlamp

As a reader of files that others wrote
I want every file to be shown, whatever is in it
so that one odd line does not close my viewer.

## Refinement

* Found on 2026-12-27 by the random texts of formulas-in-the-model; the program built
  from `main` that day has it. Whether 0.2.0 has it is to be looked at: it had an older
  comrak.
* A footnote whose label is a form feed or a vertical tab (`[^\x0c]:[^\x0c]`, eight bytes)
  makes comrak 1.4 panic (`number_footnote_references`: the label of the reference is
  not among the definitions, probably since the two are trimmed by different rules).
  `pathlamp render` ends with 101, and so does the viewer, also when the file it shows
  is changed to that while it runs: the reader's session is gone.
* Two mends, both wanted:
  * the cause: these two characters are nothing to markdown. They can be stand-ins
    while the parser reads, as other characters are already (`read` in the `blocks`
    module);
  * a net: a panic in the parser is caught, and the text is shown as a plain text
    document, with a message. The one reason to know of it is a text nobody has tried.
    The restore routine keeps a panic's message for the end of the program: a caught one
    is not kept (formula-bitmaps in markdown 6 needs the same for a drawing library).
* A report to comrak is written under Andreas's name, so he decides about that.

## Acceptance criteria

- [ ] The example, with either character, alone, in a quote, a list and a table, is shown;
      its text is on the screen, and nothing of a stand-in.
- [ ] A viewer that shows a file which is changed to that text goes on, by the file
      watcher and by `doc.reload`.
- [ ] Property: random bytes and random pieces of markdown with these characters never
      panic (some millions once, in release).
- [ ] A parser that is made to panic on purpose in a test: the file is shown as text, the
      message says so, the viewer goes on, and nothing is printed at its end.
- [ ] `is_beyond_the_parser` in the tests of formulas-in-the-model is gone.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-core, pathlamp-term (the message kept).
* **Depends on:** formulas-in-the-model, for its tests only.
* **Split roles** (P100). **Points:** 3. **Model:** opus.
