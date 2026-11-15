# Milestone 5 — Live documents: notes

Working notes of [the milestone](../milestone-5-live-documents.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## Demo (2026-10-17)

Run by Andreas, every step passed: a file rewritten with 80 lines
inserted above kept the view on "Architecture › Crates" (line 83 →
163); a renamed heading reported the stage; a pipe streamed while
being written; `git log --color` and `git diff --color` kept their
colours; the hostile fixtures executed nothing (skipped in coloured
input, `^[` without SGR); a 200 000-line text file opened at once,
`G` and `/` were immediate, and its contents pane was empty. All 12
stories merged. **The milestone is ticked when its mutants have run**
(P40): the run of 2026-10-17 could not start, its baseline crashed
(release 2, test-crashes).

## Mutants, 2026-11-15

Run on `main` at 4fef9369 in the `verify-main` worktree, `-j 2`, one
crate at a time, an empty `XDG_CONFIG_HOME`, `--features tree-sitter`
for codeless and codeless-core. The stories were committed straight
onto `main`, so the code was found by commit message (100 commits) and
turned into a net diff of the lines still in `main` from those commits
(`git blame` at HEAD), as for ext 2. About 2 h 55 min in all.

| crate | found | caught | missed | unviable | timeouts |
|---|---|---|---|---|---|
| codeless-text | 14 | 13 | 1 | 0 | 0 |
| codeless-model | 6 | 3 | 3 | 0 | 0 |
| codeless-platform | 6 | 5 | 1 | 0 | 0 |
| codeless-nav | 81 | 64 | 8 | 7 | 2 |
| codeless-fs | 33 | 27 | 0 | 6 | 0 |
| codeless-source | 153 | 103 | 8 | 2 | 40 |
| codeless-layout | 144 | 125 | 5 | 14 | 0 |
| codeless-core | 86 | 40 | 21 | 25 | 0 |
| codeless | 18 | 16 | 0 | 2 | 0 |
| codeless-tui | 342 | 294 | 0 | 38 | 10 |

47 survivors, in two stories: m5-mutants-libs (26, among them seven in
`ansi.rs`, where coloured input is made safe) and m5-mutants-core (21,
16 of them in `stream.rs`, most likely covered by the binary's
standard-input tests, which a `--package codeless-core` run does not
run: that story reruns them with those tests first). A timeout counts
as caught (an endless loop). The milestone is ticked after both.

After the two stories (2026-11-15): of the 26 library survivors 14 are
caught by new tests and 12 are equivalent (reasons in m5-mutants-libs'
"As built"); of the 21 core survivors 20 are caught by the binary's
standard-input tests once those run, one is equivalent, and one new
test catches a mutant the first run had not listed. The milestone is
ticked.
