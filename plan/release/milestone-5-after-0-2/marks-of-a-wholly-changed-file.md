# The change marks of a wholly changed file come at once

As a reader of a large file that a formatter has gone over
I want its change marks without a wait
so that no processor is busy for nothing.

## Refinement

* **Found 2026-12-30** by a review by reading, and measured (release): the server's processor time with every line changed is 0.05 s for 15,000 lines, 0.19 s for 30,000 and 0.49 s for 60,000, so some 12 s for 300,000. Older. The main loop is not held.
* `mark_change` in `crates/pathlamp-git/src/marks.rs` goes through all marks so far for each added line (`found.retain`). Marks come in order of their lines, so only the last can be of the same line.
* The job (`crates/pathlamp-core/src/commands/git_marks.rs`) does not look for a cancel after git has answered; when the loop is linear that is enough as it is.

## Acceptance criteria

- [ ] Property: the marks of random diffs are those of the present function (kept in the test).
- [ ] 300,000 changed lines take at most some ten times what 30,000 do.

## Execution notes

* **Crates:** pathlamp-git. One implementer, test-first.
* **Points:** 1. **Model:** sonnet.
