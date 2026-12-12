# A key typed into `/` on a large document answers within a frame

As a reader searching a large file
I want each key I type into `/` to show its matches at once
so that searching a long log never stalls the viewer.

## Refinement

* **Found 2026-12-11** by paste-search-budget: in a debug build, any
  key typed into the `/` prompt on a 50 000-line (3.5 MB) document
  takes about 1.3 s, whether the pattern is one character or 64 KiB;
  3 s and more under load. On 5 000 lines a 2 KiB paste took 325 ms,
  a 64 KiB one 540-564 ms. The match itself is not the cost: scanning
  3.5 MB took 40-80 ms. The rest is somewhere else in the keystroke's
  path (`search.update`'s result, highlights, the cursor move, the
  redraw).
* **Read first:** measure a release build too (the hard rule is a
  frame on the machine a reader uses, not a debug build); profile the
  path of one key in `/` on a 50 000-line file and name where the time
  goes before changing anything. If the fix is a job for the search
  (the hard rule's "long work is a job") or a change in what
  `search.update` returns, stop and report: that is a behaviour or
  contract change for the orchestrator.
* **Split roles:** none unless the fix touches the main loop (then
  report first). **Points:** 3. **Model:** opus.

## Acceptance criteria

- [x] A budget test: one key into `/` on a 50 000-line document stays
      within the repository's frame budget for the build it runs in
      (red before the fix).
- [x] What took the time, and what was changed, is in "As built", with
      numbers before and after (debug and release).

## Execution notes

* **Files:** `crates/codeless-core/src/commands/search*`, the tui's
  search sync and drawing (`crates/codeless-tui/src/search.rs`,
  `search_marks.rs`); tests beside `crates/codeless-tui/tests/paste_search_budget.rs`.
* **Depends on:** paste-search-budget.

## As built

**Where the time went.** Measured with timers put around each step of
the view's catch-up after a key (scratch only, not committed; `perf`
is not allowed on this machine). The document was the one of
`paste_search_budget.rs` at 50 000 lines (3.5 MiB markdown, a heading
every 500 lines and the lines between as one paragraph). One key in
`/`, before the fix:

| Step | Debug | Release |
|---|---|---|
| `search.update` (the match) | 5-40 ms | 0-10 ms |
| `view::follow`: the document laid out again | 720-800 ms | 110-120 ms |
| `nav.breadcrumbs`: the markdown parsed again | 490-590 ms | 65-75 ms |
| Drawing | under 1 ms | under 1 ms |
| **One key** | **1.3 s** | **200 ms** |

* `view::follow` ran at every change of the session's generation,
  which every `search.update` makes. It copied the document, made new
  layout closures and laid the area out anew, which throws away the
  height pass. That pass then measured at least 64 blocks again; here
  those are 32 paragraphs of 500 lines, about 1 MiB of text.
* `nav.breadcrumbs`, which the breadcrumbs bar asks for again when the
  cursor's line changes, parsed the whole markdown text again to read
  its headings.

Other shapes, before the fix: one paragraph to a line (50 000 blocks)
took 650 ms in debug and 77 ms in release, nearly all of it the
breadcrumbs. A `.log` of the same lines (a text document, no headings)
took 54 ms and 5 ms. So the cost was the markdown, not the search.

**What was changed.**

* `nav.breadcrumbs` reads the headings from the document as it is held.
  A markdown or help document is held already parsed, and implicit
  links are woven only into the copy `Session::current_document`
  returns. Its result is unchanged.
* `view::follow` keeps the layout of a document the area already shows
  at the same revision and with the same change marks, when the record
  view is off. It moves only the top and the cursor, and ends the link
  hints and the focused link as a layout does. The document is copied
  only when it is laid out. Any other change (another document, a
  reload, other change marks, the directory pane focused) is laid out
  as before.

**After**, the same keys (`l`, `i`, `n`, `e`, `z`):

| Document | Debug | Release |
|---|---|---|
| Markdown, paragraphs of 500 lines | 60-106 ms | 1-13 ms |
| Markdown, one paragraph to a line | 62-100 ms | 2-11 ms |
| `.log` | 60-97 ms | 1-13 ms |

What is left in a debug build is mostly `search.update` (40 ms or more
for 3.5 MiB). The slowest key is the first one, `l`, which matches
every line.

**The test.** `crates/codeless-tui/tests/search_keystroke_budget.rs`
types `l i n e z` into `/` through the loop and times each key. The
bound depends on the build: 50 ms in release (three frames, loose
enough for a loaded machine) and 400 ms in debug (no 16 ms frame is
possible there: the match alone takes 40 ms). Before the fix it
failed in both builds, at 1.37 s in debug and 210 ms in release.

**Found on the side, not fixed.** The first catch-up after opening this
document takes about 3.9 s in a debug build, in
`crate::implicit::refresh` (asking `doc.links`). That happens once for
each document and revision, not at every key. Release not measured.
