# An `.editorconfig` is matched in a time that its size bounds

As a reader of a repository I have just cloned
I want its `.editorconfig` to cost next to nothing, whatever is in it
so that opening a file cannot stop the viewer.

## Refinement

* **Found 2026-12-27** by the review of project-files-looked-at-first; older, 0.2.0 has it. Security. The library
  `ec4rs` matches the patterns of the sections by going back and trying again, without a bound: a section header of 196
  bytes with `{a,aa}` thirty times does not come to an end, one of 457 bytes takes 13 s, a hundred ranges
  `[\x02-\U0010ffff]` in one header take 457 MB, and nested braces overflow the stack and abort pathlamp with the
  terminal taken over. All on the main loop, when a file is opened.
* **Settled:** pathlamp reads the file itself, which is simple (sections, `key = value`, comments, `root`), and matches
  the patterns without going back. `ec4rs` goes.
  A header is at most 4,096 characters, as the specification has it; one that is longer matches nothing.
  A file is at most 128 KiB, those of one lookup together at most 256 KiB: what is above
  is left out with the message there is. The whole of a lookup stays below a frame.
* What is read is what was: the properties that pathlamp uses, by the EditorConfig specification.

* **Settled after the tests, 2026-12-27:** one `regex` for each section is too slow at the limits (160 ms for one file in a
  release build), so the matcher keeps the set of places a pattern can be at, by itself, without recursion. `ec4rs`
  leaves the product and stays as a dependency of the tests. Of the files above the total only the first is named.
  Where `ec4rs` was wrong by the specification the reader sees sections that begin to hold, `[src/*/x.rs]` first of all:
  that goes into the changelog. What the specification leaves open stays as `ec4rs` has it. With 256 KiB at most
  a whole lookup stays near a frame in a release build at the worst.

## Acceptance criteria

- [x] The hostile files above, and random ones by a generator of nested, repeated and wide patterns up to the limits, are
      answered within a budget, in time and memory, that grows with their size only.
- [x] For ordinary patterns the result is that of `ec4rs` (property, with it as a dependency of the tests alone), and
      where the two differ the specification says who is right.
- [x] 1,500 nested directories with an `.editorconfig` at the limit each open in little time and memory.

## Execution notes

* **Crates:** pathlamp-fs. **Split roles** (P100).
* **Points:** 3. **Model:** opus.

**Verified 2026-12-27** by the orchestrating session: 7 red commits proven. Independent opus review: 5.6 million matches of random patterns without a panic, the slowest 11 ms; a look-up can pass a frame with very long numbers and a very long path (story editorconfig-long-numbers). Full `ci` of the joined branch at 74b758ec: 12,144 tests passed, none failed.
