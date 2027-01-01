# Milestone 6 — Left from 0.3

Goal: what 0.3 did not wait for: faults of low priority, what waits for
somebody else's release or for a choice of keys, and what is still open
when 0.3 is published.

Phase: 9 (0.7: Andreas, 2026-12-31, P136)
Depends on: release/milestone-5, markdown/milestone-6; after 0.6.

⚠️ Andreas picks the keys that scroll a tall record (record-view-scroll).

⚠️ code-spans-after-an-open-one waits for comrak 1.5.0. It may be done
earlier if that comes out.

Demo: a record taller than the screen is scrolled, and its formulas are drawn.

⚠️ request-waits-beside-the-loop changes the contract: the orchestrator settles the
questions at the end of its [design](milestone-6-left-from-0-3/requests-never-hold-the-viewer.md) first.

**New findings do not go here any more** (P147): one that is not serious
goes to "Bugs to triage" in the [backlog](../backlog.md), a serious one to
0.3 ([milestone 5](milestone-5-after-0-2.md)).

More from the [backlog](../backlog.md) may be added; Andreas chooses it later.

## Stories

* [ ] [A record taller than the screen can be scrolled](milestone-6-left-from-0-3/record-view-scroll.md) — 3 pts (found 2026-12-12 by record-selection's plan; after it)
* [ ] [Escape gives back the place also in the record view and after a resize](milestone-6-left-from-0-3/prompt-over-a-record.md) — 2 pts (found 2026-12-26 by the review of prompt-keeps-the-selection; low priority; split roles)
* [ ] [The vi profile has a key for the lines that match](milestone-6-left-from-0-3/filter-key-in-vi.md) — 1 pts (Andreas, 2026-12-26, P121; low priority; split roles)
* [ ] [`=` `=` gives back the screen also after a reload, and for JSON](milestone-6-left-from-0-3/switch-keeps-the-screen.md) — 2 pts (found 2026-12-26 by the reviews of markdown-as-written; low priority; split roles)
* [ ] [Code after backticks that are never closed is still code](milestone-6-left-from-0-3/code-spans-after-an-open-one.md) — 3 pts (found 2026-12-27 by the tests of formulas-in-the-model; older; 0.2.0 has it; split roles)
* [ ] [The record view draws formulas](milestone-6-left-from-0-3/formulas-in-the-record-view.md) — 3 pts (from the backlog; after record-view-scroll)
* [ ] [A reload of a large markdown file with many formulas does not hold the viewer](milestone-6-left-from-0-3/large-markdown-reload-beside-the-loop.md) — 3 pts (from the backlog; measured first)
* [ ] [The crates 0.3 did not wait for get a mutation test in bounds](milestone-6-left-from-0-3/mutants-of-the-other-crates.md) — 5 pts (Andreas, 2026-12-31: after 0.3)
* [ ] [Backslashes in inline HTML have their own places](milestone-6-left-from-0-3/backslashes-in-inline-html.md) — 2 pts (found 2026-12-31 by the review of nul-is-no-white-space; older; split roles)
* [ ] [A reload of a very long line that changed does not hold the viewer](milestone-6-left-from-0-3/long-line-reload-cost.md) — 5 pts (found 2026-12-24 by the second review of typed-place-after-resize; partly older; split roles)
* [ ] [The parsed markdown comes without a stop for a reader who has scrolled](milestone-6-left-from-0-3/exchange-in-scrolled-markdown.md) — 5 pts (found by the review of large-file-parsed-beside-the-loop 2026-12-29: the exchange takes 1 to 2 s for a reader far down in 10 MB of markdown)
* [ ] [A page down in a large markdown file takes no longer than a frame](milestone-6-left-from-0-3/page-down-in-a-large-markdown.md) — 3 pts (found 2026-12-26 by the same review; older; split roles)
* [ ] [A long line of JSON is formatted in less memory](milestone-6-left-from-0-3/long-line-formatted-in-less-memory.md) — 3 pts (found 2026-12-28 by a demo; older; split roles)
* [ ] [Going to the end of a long list of results does not hold the viewer](milestone-6-left-from-0-3/long-list-measured.md) — 3 pts (found 2026-12-26 by wrap-off-in-results; older; split roles)
* [ ] [Code with long lines has its colours soon and holds no key](milestone-6-left-from-0-3/code-with-long-lines-coloured.md) — 2 pts (found 2026-12-27 by tex-colours; older; split roles)
* [ ] [The change marks of a wholly changed file come at once](milestone-6-left-from-0-3/marks-of-a-wholly-changed-file.md) — 1 pts (found by the review of 2026-12-30 of merges that had none; older)
* [ ] [Escape after several reloads gives the place the view would have](milestone-6-left-from-0-3/prompt-over-several-reloads.md) — 2 pts (found 2026-12-24 by the second review of typed-place-after-resize; split roles)
* [ ] [A lower screen scrolls instead of moving the cursor](milestone-6-left-from-0-3/lower-screen-keeps-cursor.md) — 2 pts (found 2026-12-24 by resize-keeps-match; as vim; split roles)
* [ ] [Back goes to the row left also when the file changed above it](milestone-6-left-from-0-3/back-to-the-row-in-a-changed-file.md) — 3 pts (found 2026-12-24 by the review of resize-keeps-match; partly older; split roles)
* [ ] [The record view marks a changed field](milestone-6-left-from-0-3/marks-in-the-record-view.md) — 2 pts (found by the test writer of record-of-empty-cells 2026-12-30)
* [ ] [`search.matches` has a limit and says so](milestone-6-left-from-0-3/search-matches-limit.md) — 2 pts (split from search-does-not-freeze, 2026-12-24; after 0.2.0; split roles)
* [ ] [A request that searches lets others go on](milestone-6-left-from-0-3/request-waits-beside-the-loop.md) — 5 pts (split 2027-01-01 from requests-never-hold-the-viewer, as the four after it; older; after filter-beside-the-loop; split roles)
* [ ] [A script that searches a whole file lets others go on](milestone-6-left-from-0-3/file-searches-beside-the-loop.md) — 5 pts (older; after the one before; split roles)
* [ ] [An array of requests and the lines of a command go on where they stopped](milestone-6-left-from-0-3/arrays-and-lines-go-on.md) — 5 pts (older; after request-waits-beside-the-loop; split roles)
* [ ] [Keys fed by a script go on where they stopped](milestone-6-left-from-0-3/fed-keys-go-on.md) — 3 pts (older; after the one before; split roles)
* [ ] [`pathlamp +/pattern` shows the file first](milestone-6-left-from-0-3/pattern-at-start-after-the-file.md) — 2 pts (older; after request-waits-beside-the-loop)
* [ ] [The check `opened-files` sees the rest of the ways to open a file](milestone-6-left-from-0-3/opened-files-more-forms.md) — 2 pts (found 2026-12-27 by the same review; after tags-and-ignores-in-bounds; split roles)
* [ ] [A test program that dies says how, and the one on macOS is explained](milestone-6-left-from-0-3/test-program-died-on-macos.md) — 3 pts (found 2026-12-24 by CI on macOS; split roles); first criterion done 2026-12-26
* [ ] [A program that codegraph leaves behind does not hold the answer](milestone-6-left-from-0-3/codegraph-output-kept-open.md) — 1 pts (found 2026-12-31 by the review of the system before 0.3; older)
* [ ] [No program and no settings are taken from the folder one stands in](milestone-6-left-from-0-3/nothing-found-by-the-folder.md) — 2 pts (found 2026-12-31 by the review of the system before 0.3; older; security, low)
* [ ] [A place left in a large file has the anchor of its own line](milestone-6-left-from-0-3/left-place-in-a-large-file-has-its-anchor.md) — 1 pts (found 2026-12-31 by a comparison with 0.2; misleads a script only)
* [ ] [Tall formulas and extreme widths cost in proportion](milestone-6-left-from-0-3/extremes-of-drawings-and-widths.md) — 2 pts (found 2026-12-31 by the review of hostile files; low)
* [ ] [A selection that a script made keeps its end when a key moves the cursor](milestone-6-left-from-0-3/scripted-selection-keeps-its-end.md) — 1 pts (found 2026-12-31 by the second review of wheel-leaves-a-selection; older)

Total: 89 pts
