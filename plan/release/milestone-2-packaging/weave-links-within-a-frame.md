# The turn that weaves found links in stays within a frame

As a reader of a large markdown file
I want the moment its links are found to cost no visible pause
so that scrolling stays smooth while the links appear.

## Refinement

* **Found 2026-12-17** by implicit-links-budget-on-runners (its as-built
  notes have the breakdown): the turn that collects the link-detection
  job and calls `reweave` (`crates/pathlamp-tui/src/view.rs`) takes
  61-95 ms in debug and 18-27 ms in release here on the 50 000-line
  document of `crates/pathlamp-tui/tests/implicit_links_budget.rs`:
  over one frame, against the hard rule (CLAUDE.md: no command blocks
  the main loop longer than a frame).
* **Where it goes (debug):** `Session::current_document` copies the
  whole 3.5 MiB document to weave the links in (15-28 ms;
  current-document-cost kept this one copy on purpose, as it was one
  turn); dropping the replaced document (6-14 ms); `keep` measures the
  changed block again (19-27 ms) and `slide` lays it out again
  (18-22 ms).
* **Options** (read before choosing; any change to a documented
  contract goes to the orchestrator): weave without a copy (links as
  an overlay, or move the document instead of cloning); drop the old
  document off the loop (a thread or a job); measure the changed block
  once for `keep` and `slide`.

## Acceptance criteria

- [ ] A budget test in release: the collect turn on the 50 000-line
      document stays under 16 ms (red first; the debug bound from the
      measurement, with the reason in the test).
- [ ] No behaviour change: the existing implicit-links tests pass
      unchanged.

## Execution notes

* **Crates:** pathlamp-tui, maybe pathlamp-core. **Split roles**
  (P100). Adjust before dispatch: measure, then choose.
* **Points:** 5. **Model:** sonnet (writer), sonnet or opus
  (implementer).
