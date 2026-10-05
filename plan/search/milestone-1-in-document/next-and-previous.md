# Next and previous match

As a keyboard user
I want to jump to the next or previous match from my cursor, with a count
so that I can step through occurrences without restarting the search.

## Refinement

* `search.next count=N` and `search.prev count=N` move N matches
  forward or backward from the current cursor position, not from the
  last match found — correct even after the cursor moved some other
  way.
* Both use the active session's pattern and options: the one most
  recently set by `search.start`/`search.update`, whether or not the
  session is still open (matches less's `n`/`N` after a search has
  been accepted).
* `count` defaults to 1.
* Wrapping past the start or end of the document is allowed and
  reported in the result as `wrapped: true`.
* Calling either command with no pattern ever set (no `search.start`
  this session) returns error 1002 (nothing to do).
* `search.next`/`search.prev` move the cursor like any in-document
  motion; they do not push navigation history, matching the rule that
  scrolling and line motion do not create history entries (the
  navigation track's jump rules).

## Acceptance criteria

- [x] `search.next count=3` from before the first match lands on the
      third match after the cursor.
- [x] `search.prev` wraps from the first match to the last when
      `count` exceeds the matches before the cursor, and reports
      `wrapped: true`.
- [x] `search.next` before any pattern has been set returns error
      1002.
- [x] `nav.back` after a `search.next` call still returns to the
      location before the search session started, not to the previous
      match, confirming no history entry was pushed.
- [x] `codeless ctl search.next count=2` (dispatcher / CLI level)
      returns the expected match location.

## Execution notes

* **Crates:** codeless-search
* **Commands:** `search.next`, `search.prev` (new)
* **Depends on:** search-session
* **Model:** sonnet
