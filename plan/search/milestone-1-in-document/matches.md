# Matches for highlighting

As a reader
I want to retrieve every match in a visible range
so that a client can highlight them as I scroll.

## Refinement

* `search.matches range={start,end}` returns every match of the
  active session's pattern whose range intersects the given source
  range — a lookup against the already-computed match set, never a
  fresh scan.
* `range` is optional; omitted, it returns every match in the
  document.
* Each match is returned with its `Range` and its index in the
  ordered match list, so a client can label "match 3 of 12".
* `search.clear` empties the match set and turns highlighting off —
  the equivalent of less's `ESC-u` (`docs/research/web-and-navigator-
  ux.md`, B3) — without touching the cursor or the view. This is
  different from `search.abort`, which also undoes the navigation.
* `search.matches` with no active session (nothing searched yet, or
  already cleared) returns an empty `matches` array, not an error.

## Acceptance criteria

- [ ] `search.matches range={...}` returns only matches overlapping
      the given range, each as a `Range` with an index.
- [ ] `search.matches` with no active session returns
      `{"matches": []}`.
- [ ] `search.clear` empties the match set: a following
      `search.matches` call returns none, while the cursor and view
      stay unchanged.
- [ ] `codeless ctl search.start pattern=... && codeless ctl
      search.matches` (dispatcher / CLI level) returns a non-empty
      list for a pattern known to match the fixture.

## Execution notes

* **Crates:** codeless-search
* **Commands:** `search.matches`, `search.clear` (new)
* **Depends on:** search-session
* **Model:** sonnet
