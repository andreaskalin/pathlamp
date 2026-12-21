# A reload while a search is typed leaves the cursor where typing left it

As a reader in the cursor mode
I want a file that changes while I type a search not to move the cursor
so that the screen does not jump under what I am typing.

## Refinement

* **Found 2026-12-20** by a test of search-return-place that failed now
  and then; older than that story (the same on `main`, 2f68da26).
* While a search is typed the column cursor stays where it is, or on the
  nearest row of the screen when the match scrolled it away. A reload then
  puts it on the match, as if the search had been accepted, also when the
  text read is the same. Seen: `zebra` typed, cursor (36, 8); after
  `doc.reload` of the same text, or the watcher's reload, (41, 1), the
  match. Escape goes back to the right place since search-return-place.
* Not looked at: whether the top moves too, and what the next typed
  character and Enter do after it.

## Acceptance criteria

- [ ] While a search is typed, a reload of the same text, and one that
      adds lines above, leaves the cursor on the text and the row of the
      screen where typing left it, and the match highlighted.

## Execution notes

* **Crates:** pathlamp-tui. **Split roles** (P100). After
  search-return-place.
* **Points:** 5 (2 before its special cases). **Model:** sonnet (writer), opus (implementer).

## As built (2026-12-20)

* **A reload is the line typed once more, in the new text**
  (`over_reload` in `crates/pathlamp-tui/src/search_mode.rs`). The session
  has only found its old match again by its text. In the cursor mode the
  view has it go to where the search is now (`Session::show_search` and
  `search_location`, hidden, not commands; the search is not made again),
  but only while the search was the last to move the session (a `nav.update`
  is no move), and shows that as it shows a typed character after a reload: from the
  origin of search-return-place.
* **Unless nothing changed around it.** Where the lines from the search's
  start, the match and the screen's top down to the cursor are the same in
  the new text, and as far from each other, the place shown is held, as
  over any reload. Else the same text read again could move the screen,
  which depends on the order the characters were typed in. After the same
  text the next character goes on from the screen shown; after another it
  goes on from where the search began, as `search_return_place.rs` says.
* **The reader's own motion wins.** The view remembers where typing left it
  (`DocView::typed`), over new layouts and a lower screen too. A view
  scrolled since is held, as before, also one scrolled sideways.
* **A view that something else has moved keeps its place** (`Typed::moved`):
  after a new layout or a lower screen the cursor is not where typing alone
  would have it, so typing the line once more would undo that. The place is
  found again by its text, as over any reload. Only a match that the reload
  takes off the screen, or brings, is gone to, in the rows there are; one
  that the lower screen had hidden stays hidden. The same when the plan of
  formatted JSON is made.
* **Formatted JSON:** a plan made by a job ends with the line typed once
  more if it was typed in the text as written meanwhile, and so does a
  reload that makes the text valid or invalid.
* **With the cursor mode off nothing changed**, and nothing for a search
  that a script runs without a prompt.
* **Changed for the reader beyond the criterion:** a new layout while a
  search is typed (line numbers, a resize, a first sideways scroll, change
  marks) no longer puts the cursor on the match either, with or without a
  reload. The marks of a reload are such a layout.
* **Not as a viewer that had the new text first:**
  * lines added at the end do not scroll a screen that stood at the end of
    the old text;
  * on the nearest row of a screen that scrolled away from the start, the
    cursor keeps its column, where a reload before the search would have
    given another;
  * after an edit nearer by, the match is gone to once, not through each
    character typed, so it may be on another row of the screen;
  * in a document of one line changed in many places the session and the
    view find the start apart, as on `main`.
* Tests of this step: `crates/pathlamp-tui/tests/reload_while_typing_cases.rs`.

## Review before the merge (2026-12-20): fix first

`xtask red`: 13 of 13 red commits red. The full suite was not run to its end
on the branch. The review was cut short by a reboot; of what it tried, the
wanted behaviour works, the cursor mode off is as on `main` (0 of 2400
random runs differ), and a reload costs at most about 5 ms more (release).
To fix, each with a red test first:

1. **A lower screen, then a reload, moves the view back to where the search
   began.** 40x12, `a.txt` of the probe, cursor 9:50: `/`, `zebra` (no
   match), `view.resize` to 40x7, a reload that changes a line on the
   screen: line 6, top 6 becomes line 9, top 9; `main` and a viewer with the
   new text first stay at line 6. From `still_typed` in `ViewState::settle`
   (commit a4e89266); without it that commit's own test fails.
2. **A place that another command gave the session is lost at a reload**
   (a script only). `show_search` does not check that the session was at the
   search's location before. (a) `nav.goto` and then `doc.reload` in one
   request, when the history keeps its length; (b) `search.next` while
   typing, then a reload; (c) `doc.open` of the current file while typing,
   then a reload that removes the match. Idea, not tried: record the place
   as typed only when the session's location is the search's; for one
   request, decide it in `Open::reload`, which has both values. The comment
   on `over_reload` says that this works already.

Judged hard to follow: "typed" lives in four places (`DocView::typed`,
`HeldPlace::typed`, `still_typed`, `as_written`). A simpler shape, which would
also serve search-place-mode-off: `Open::reload` puts the location on the
search's new one when it was on the old one. Consider it before fixing 2.

Not covered: large JSON whose plan job ends late; `user.follow`; change marks
while typing; a 16 MiB line with 730 000 matches, which did not end in many
minutes on the branch (not measured on `main`: do that first).

Tests for 1 and 2 (2026-12-21): `reload_while_typing_places.rs`, five tests,
red on the branch. Those for 2 pass on `main`. The one for 1 also compared the
top row with a viewer that had the new text first; the orchestrator took that
out, since `main` holds the screen's text there and differs by a row only
because the new text wraps to fewer rows.

### How the two items were fixed (2026-12-21)

1. **The lower screen.** First by remembering the rows of the screen typed in
   and of the lowest since; replaced after the second review, below.
2. **The place another command gave.** The session records when the search
   moved its location (`Open::searched_at`). `search_location` is `None`
   once another command has moved it, and `show_search` then does nothing;
   so neither is such a place kept as typed. Nothing in the view decides it
   any more: the test for a place found again by its text, which could not
   tell a `nav.goto` from a typed character, is gone.

**The simpler shape was not taken as written.** `Open::reload` moving the
location itself would change what `doc.reload` does with the cursor mode off
and for a client without a view, which is search-place-mode-off's to decide.
Comparing the two locations at the reload fails too: after a lower screen the
view reports its cursor (`nav.update`), so the session is off the search's
place though the reader did nothing. What was used of the idea is that the
session, not the view, says whose the place is. Tried as well: holding the
view whenever the search is at the same text after the reload, which would
make `Typed::shift` unnecessary. It gives the wrong column when the line the
search began at is gone, and by its design would leave a match off the screen
when lines are added between it and the cursor (not tried).

**Left:** a script's own `nav.update` while typing is not told from the
view's report, so a reload that types the line once more takes the session
back to the search.

### Second review (2026-12-21): two findings, fixed

1. **A resize of width and height together, then a reload, moved the cursor
   off its line** (40x12 to 30x7: line 9 to 6), also after going back to the
   old size, and in large JSON before the reload or the job's end. The first
   fix took every lower screen to have moved the cursor by the rows it lost;
   a new width lays the text out again and keeps the cursor on its line. Now
   nothing is computed from sizes: a view that something else moved is held
   (`Typed::moved`, above), and `Typed::rows`, `lowest` and `again` are gone.
2. **`view.hscroll` while typing, then a reload of changed lines, went back
   to 0.** The first sideways scroll lays the text out again and was taken
   for a new layout. It ends the typed place now, as any other scroll.

Runs of the review's `sizes` probe where the branch moves the cursor's line
and `main` does not (a resize while typing, then a reload that changes lines
but moves none; before, after):

| Class | No match | Match |
|---|---|---|
| Narrower and lower (192 + 192 runs) | 123, 0 | 63, 2 |
| Wider and lower (96 + 96) | 73, 0 | 33, 3 |
| Narrower and lower, and back (48 + 48) | 37, 0 | 22, 1 |
| Lower only (96 + 96) | 6, 0 | 22, 1 |

The seven left all have a match. They were not traced one by one; what fits
them is a match that the reload took off the screen, or a view that the resize
had not moved, where the line is typed once more.

## Second review (2026-12-21): merge

1500 random runs with the cursor mode off: no difference from `main`. 2500
with it on: no panic, no new kind of difference. Left, filed as
typed-place-after-resize: after a resize that did not move the view, a reload
that changes a line on the screen types the line once more, and may scroll
although the match was on the screen already (18 of 2112 resize cases).
