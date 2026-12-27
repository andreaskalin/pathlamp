# Tags that name one place in many ways are looked at once

As a reader of a project with a strange `tags` file
I want a definition to be answered at once
so that no `tags` file can hold the viewer.

## Refinement

* **Found 2026-12-27** by the second look at tags-and-ignores-in-bounds; older and far worse before that story. 200 tags of
  one name that spell the same file differently (`one.c`, `./one.c`, `././one.c`) each go through the same long line: with
  8 MiB of `xhelper ` on it `sym.definition` took 3.9 s, with `éhelper ` 6.2 s, on the main loop.
* **Settled 2026-12-27:** compare places by their canonical path, line and column (`locate`, pathlamp-core's providers), after
  `canonical_under`, and go through a line once for each name.
* Beside it: `costly_wildcards` in pathlamp-fs's `rules.rs` counts one star too few for `\**/`; harmless, mend it here.

## Acceptance criteria

- [x] The case above is answered in the time that one tag takes, and the candidates are the same as before.
- [x] Two tags that are different places in one file are still two candidates.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-fs. **Split roles** (P100).
* **Points:** 1. **Model:** opus.

**Verified 2026-12-27:** 2 red commits proven. 200 tags for a line of 2 MiB: 4 s and now 0.05 (debug build); also without tree-sitter. Full `ci` of the three joined (cd346a08): passed, 12,546 tests.
