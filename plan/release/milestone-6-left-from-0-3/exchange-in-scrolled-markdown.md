# The parsed markdown comes without a stop for a reader who has scrolled

As a reader who scrolls in a large markdown file while it is still read
I want the parsed document to come without a stop
so that my keys are answered all the time.

## Refinement

* **Found 2026-12-29** by the review of large-file-parsed-beside-the-loop. The turn that puts the parsed document in the
  place of its text takes, for 10 MB of markdown in a release build on a loaded machine, 40 to 230 ms with the reader at
  the top, 0.6 to 1.5 s in the middle and 1.1 to 2.2 s at 90 %. A table and JSON take up to 125 ms anywhere.
* A jump to 90 % of such a file that is parsed costs the same (1.8 to 2.7 s), and a reload there more (2.9 to 5.6 s).
  Probably the heights of all blocks above are measured; not profiled yet. page-down-in-a-large-markdown looks at what
  grows with the file in each turn: do that one first, or both in one.
* **To settle at the adjustment:** the heights are measured by a job (they depend on the width and the options), in
  parts by turn, or estimated and put right when the reader comes near.

## Acceptance criteria

- [ ] The parts of the turn are measured and named here.
- [ ] The exchange, a jump to 90 % and a reload there stop the loop for some frames at most in 10 MB of markdown, by a
      budget test in times a reference; the reader's line stays.

## Execution notes

* **Crates:** pathlamp-tui, pathlamp-layout. **Split roles** (P129: the main loop). After large-file-parsed-beside-the-loop.
* **Points:** 5. **Model:** opus (ambiguous design).
