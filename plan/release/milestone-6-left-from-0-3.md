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

Total: 24 pts
