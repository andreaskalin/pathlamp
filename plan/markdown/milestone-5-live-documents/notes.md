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
