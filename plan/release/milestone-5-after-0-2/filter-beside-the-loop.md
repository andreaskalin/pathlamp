# A pattern to filter on never holds the viewer

As a reader who filters a file with `&`
I want to get out of a pattern that takes long
so that no key can lock my viewer.

## Refinement

* **Split 2027-01-01** from requests-never-hold-the-viewer, whose other parts went to release 6 (Andreas). `&` in the less
  profile asks for a pattern since 0.3 (filter-key-asks), and looks for its lines on the main loop: with `name.*zzz|` on one
  line of 1 MB no key works, `q` and ctrl-c neither. `/` was mended so before 0.2.0 (keys-never-wait-for-a-search).
* Shared design: [requests-never-hold-the-viewer](../milestone-6-left-from-0-3/requests-never-hold-the-viewer.md). No contract change.
* **As `/` does it:** a question of its own for the search worker (`What::Lines`, `Answer::Lines` in `searcher.rs`), with
  `Matcher::lines` asked now and then whether to go on, as `step` is. `filter_lines` asks through `Open::answer` with the
  patience it runs under: a key is put back and waits, a request waits as before.
* **Traps, from the code:**
  * Only for the text of an open document. A file read from the disk is read again on each run, so the question
    would be another one each time and never be answered: it waits as before.
  * `filter_lines` in `prompt/search.rs` moves the focus before it filters. A command that is put back has changed
    nothing, so the answer is there before the focus moves. The focus is why `&` beside the directory pane works at all.
  * `filter_fault` compiles the pattern on the loop: the fault is taken from the answer.
  * `open.settled()` comes first, as in `step_match`, or a typed search and this one give up each other's question.
  * `search.filter_lines` goes on the list of commands that are put back (`PUT_BACK` in `commands/keys.rs`), for a key of the
    reader's own; `prompt.accept` is on it, and brings Escape, "searching...", the keys behind and the reload.
* What is made of the lines found (the list and its layout) is still made on the loop.

## Acceptance criteria

- [x] `&`, a pattern and Enter while the search is held: "searching..." is shown and a key waits; after it the
      screen is that of a search answered at once.
- [x] Escape while it waits: no list, the history as before, the prompt closed; with the directory pane focused the
      focus is still there.
- [x] A pattern that does not compile, a reload and a close while it is held end as for a search answered at once.
- [x] `:search.filter_lines`, and a key bound to it, wait in the same way.
- [x] `search.filter_lines` with the `path` of a file that is not open is answered, by a key and by a request.
- [x] In the program: `&name.*zzz|` on 1 MB in one line, then Escape and `q`, ends it.

## Execution notes

* **Crates:** pathlamp-search, pathlamp-core, pathlamp-tui; a test in pathlamp
* **Depends on:** nothing
* **Points:** 3. **Model:** opus (the main loop: a command that is put back); one agent, since the way is that of `/`

## As built (2027-01-01)

* The worker has a question of its own for the lines that match, and `Matcher::lines` stops when told. `search.filter_lines`
  is put back as `prompt.accept` is, so `&`, `:` and a key bound to it wait as `/` does. Beside the directory pane the lines
  are found before the focus moves, and `filter_fault` is gone.
* **Other than planned:** a request finds its lines on the spot, as before, and not through `Open::answer` with
  `settled()`. It would else wait for a slow `/` that the reader is typing, which it never did.
* **Known limits:** the lines are still looked for on the loop when the file is not open: with `path`, and for `&` beside
  the directory pane when another client has closed the file. Noted in file-searches-beside-the-loop (release 6).
* A search of lines takes as long as before, within some 15 % (release build, 10 MB and 300 small files, four patterns).

**Verified** 2027-01-01 by the orchestrator: `xtask red` 2 of 2; the tests of pathlamp-search, pathlamp-core and pathlamp-tui and
the viewer's in the program. The opus review compared 240 random cases with `main` and found no fault; the three tests it missed
are added, each shown to fail without what it guards.
