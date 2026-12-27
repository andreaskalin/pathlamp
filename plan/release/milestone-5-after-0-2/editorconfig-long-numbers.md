# A number range with very long numbers costs little

As a reader of a repository I have just cloned
I want an `.editorconfig` with absurd number ranges to cost next to nothing
so that opening a file stays within a frame.

## Refinement

* **Found 2026-12-27** by the review of editorconfig-in-bounded-time; new with it. Security, small: a section name with ranges
  `{N..M}` whose numbers are very long, and a file whose path has 4,090 bytes, take 78 to 230 ms for one look-up, on the
  main loop. It is bounded, but above the frame that the story promised.
* **Settled 2026-12-27:** what matches does not change: the numbers of a range are 64 bits wide already, and a name's digits
  are compared by their number first. Only the cost goes down: by looking less often, not by another limit.

## Acceptance criteria

- [ ] A file full of ranges takes at most 3.5 times the time of one full of `[1-9]` for the same long path (4.5 to 6.5 today;
      added by the tests, since the budget of the next criterion holds already in a debug build).
- [ ] An `.editorconfig` at the limits, full of ranges with long numbers, is looked up for a path of 4,090 bytes within the
      budget that the other hostile files have in the tests of editorconfig-in-bounded-time.
- [ ] Ranges with ordinary numbers, negative ones and ones the wrong way round match as before.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100). After editorconfig-in-bounded-time.
* **Points:** 1. **Model:** opus.
