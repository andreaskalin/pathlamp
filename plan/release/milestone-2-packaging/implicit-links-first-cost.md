# Opening a large markdown file never stalls the viewer for its links

As a reader opening a long markdown file
I want the viewer to answer keys at once after it opens
so that finding the file's links never freezes it.

## Refinement

* **Found 2026-12-12** by search-keystroke-cost: the first catch-up
  after opening a 50 000-line (3.5 MiB) markdown document takes about
  3.9 s in a debug build, inside `crate::implicit::refresh`
  (`crates/codeless-tui/src/implicit.rs`), which asks `doc.links`. It
  happens once per document and revision, on the main loop. Release
  was not measured. The hard rule: no command blocks the main loop
  for longer than a frame; long work is a job.
* **Read first:** measure debug and release; name where the time goes
  (`doc.links` itself, or what `refresh` does with its answer). If the
  fix makes `doc.links` (or its use here) a job, or changes what it
  returns, stop and report: a behaviour or contract change for the
  orchestrator. If it touches the main loop, report first (split
  roles then).
* **Points:** 3. **Model:** opus.

## Acceptance criteria

- [x] A budget test: after opening a 50 000-line markdown document,
      the first turn that refreshes its links stays within the
      repository's budget for the build it runs in (as in
      `crates/codeless-tui/tests/search_keystroke_budget.rs`); red
      before the fix.
- [x] What took the time, and what was changed, is in "As built", with
      numbers before and after (debug and release).

## Execution notes

* **Files:** `crates/codeless-tui/src/implicit.rs`, the `doc.links`
  command in `crates/codeless-core`; tests beside
  `crates/codeless-tui/tests/search_keystroke_budget.rs`.
* **Depends on:** search-keystroke-cost.

## As built

**Where the time went.** Measured with timers put around each step
(scratch only, not committed), on the document of
`search_keystroke_budget.rs`: 50 000 lines, 3.5 MiB of markdown, a
heading every 500 lines and the lines between as one paragraph. It has
no implicit links. Before the fix:

| Step | Debug | Release |
|---|---|---|
| `doc.links`, asked by `refresh` when the document is shown: `markdown_of` parsed the whole markdown again | 490-515 ms | 75-115 ms |
| The rest of `doc.links` (the index lookup, starting the job) | 10 ms | 2-6 ms |
| The turn that collects the job, `reweave`: the whole document measured before | 1.57 s | 215-220 ms |
| ... the area laid out again | 770 ms | 115-120 ms |
| ... the whole document measured after | 1.60 s | 230-240 ms |
| **That turn** | **3.9-4.1 s** | **565-600 ms** |

So `doc.links` itself was not a stall of seconds, and its job was not
the cost: the reweave was. It laid out a document that had found no
links, identical to the one shown, and measured all of it twice, to
compare the whole document's line count before and after.

**What was changed.** No command, job or contract changed, nor the
loop's turn.

* `markdown_of` (`crates/codeless-core/src/commands/doc.rs`) takes the
  current markdown document as it is held, already parsed and without
  its implicit links, instead of parsing its text again. That serves
  `doc.links`, `doc.outline` and `nav.follow`.
* `reweave` (`crates/codeless-tui/src/view.rs`) lays nothing out when
  the document with its links woven in is the one the area shows (the
  area keeps the document it was laid out from; the comparison took
  3-12 ms in a debug build).
* When it does lay out, `reweave` compares the layout lines down to the
  screen's last and the cursor's, not the whole document's: what
  `place` puts the view back on.

**After**, the same document:

| | Debug | Release |
|---|---|---|
| The turn that collects the job | under 5 ms | 5-16 ms |
| `doc.links` through the loop | 11-14 ms | 7-9 ms (35-69 ms while the machine had a load of 23) |

A document that does find links still lays out once more. The same
document with one implicit link (`other.md`, which exists) in its first
paragraph: that turn took 4.1 s in debug and 670-690 ms in release
before, 935 ms and 190 ms after. What is left is the layout of the
window, which for paragraphs of 500 lines is about a third of this
document, the cost `view::follow` had at open (search-keystroke-cost).
Below a frame it would need a layout that lays out again only the
blocks the links fall in, or the relayout as a job: neither done here.

**The tests.** `crates/codeless-tui/tests/implicit_links_budget.rs`
opens the document, turns the loop by `job.list` until the job is
collected, and asserts the slowest turn stays within the build's
budget (400 ms debug, 50 ms release, as in
`search_keystroke_budget.rs`); a second test asserts the same of
`doc.links` through the loop. Red before the fix in both builds: 4.1 s
and 490 ms in debug, 600 ms and 75 ms in release. The first version of
the test timed turns that waited in the loop for the job's end; a later
commit turns by commands, so a timed turn is the loop's work. A unit
test in `crates/codeless-tui/src/window.rs` asserts that a reweave at
the top of a document of 2 000 blocks measures fewer than 500 of them
(all 2 000 before). The test of a focused link kept by a reweave now
reweaves to a twin document, since a reweave to the document shown
lays nothing out.
