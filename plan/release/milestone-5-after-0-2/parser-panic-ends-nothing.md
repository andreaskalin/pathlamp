# No markdown text can end pathlamp

As a reader of files that others wrote
I want every file to be shown, whatever is in it
so that one odd line does not close my viewer.

## Refinement

* Found on 2026-12-27 by the random texts of formulas-in-the-model; the program built
  from `main` that day has it. 0.2.0, with comrak 0.55, does not (tried with a program built
  from its tag), and 60 million
  random texts found no other panic in it: the net is not needed in a patch of 0.2.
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

## Settled (2026-12-27)

* **The net is in `pathlamp_markdown`**, where every caller has it: opening, a reload, `render`,
  `serve`, search, the index, previews, `nav.goto` to a heading. `parse` catches a panic of the
  parser and gives a document of the kind `text`, a line block to a line, with `parse_failed`.
* **Contract** (the orchestrator, before the tests): `doc.open`, `doc.parse` and `doc.info` have
  `parse_failed: true` for such a document, absent for any other. The viewer's message line says
  `shown as text: the markdown parser failed on this file`. `pathlamp render` prints the text, says the
  same on standard error and ends with 0. A reload that can be parsed again shows it rendered.
* **The panic's message is not printed or kept:** the crate says whether this thread is parsing
  (`is_parsing`), and the hooks of the program ask it.
* **The cause is wider** (the study of 2026-12-27, 81 million texts): any white space beside the blank,
  tab and line end at the start or the end of a footnote's label, a no-break space too, when the
  definition refers to itself (`[^<nbsp>a]: x [^<nbsp>a]`). comrak seems to normalise the label of
  such a definition twice, and gets another label the second time. So a stand-in for two control
  characters does not mend it, and white space outside such labels stays as it is.
* Neither version overflows the stack at 100,000 levels of 28 kinds of nesting; in `main` time grows
  with the text for 107 patterns up to 4 MB.
* A net for panics catches neither a stack overflow nor time without end: deep nesting and time are
  measured for both versions of comrak, and get limits of their own if they need them (`MAX_DEPTH`
  is there).

## Acceptance criteria

- [x] The example, with either character, alone, in a quote, a list and a table, is shown;
      its text is on the screen, and nothing of a stand-in.
- [x] A viewer that shows a file which is changed to that text goes on, by the file
      watcher and by `doc.reload`.
- [x] Property: random bytes and random pieces of markdown with these characters never
      panic (some millions once, in release).
- [x] A parser that is made to panic on purpose in a test: the file is shown as text, the
      message says so, the viewer goes on, and nothing is printed at its end.
- [x] `is_beyond_the_parser` in the tests of formulas-in-the-model is gone.

## Execution notes

* **Crates:** pathlamp-markdown, pathlamp-core, pathlamp-term (the message kept).
* **Depends on:** formulas-in-the-model, for its tests only.
* **Split roles** (P100). **Points:** 3. **Model:** opus.

## As built

* The net is `net.rs` in pathlamp-markdown, and what stands for the white space is in `labels.rs`: only in
  the label of a definition that can be one, and in the references to it, and each character as long as what it
  stands for. A text that has every unusual control character itself gets none, and the net has it.
* Labels that differ only in their odd white space were one label and are two now.
* A caught panic is not printed, so `parse_failed` is its only sign: the tests of random texts in
  pathlamp-markdown, -core and -tui look at it, or the net would hide a fault of our own from them.
* The cause in comrak: with `leave_footnote_definitions` a footnote that only refers to itself is walked
  twice. A report is written, and waits until 0.2.1 is published (P125).

**Verified** 2026-12-27 by the orchestrator: the diffs read; `xtask red` 14 of 14; an opus review (20 million
random texts against `main`, "merge") found four small faults, all mended; 6.8 million texts more after that,
and no parser that failed; the full `ci` at `6b552df9`, 12,423 tests.
