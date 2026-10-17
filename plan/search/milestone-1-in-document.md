# Milestone 1 — In-document search

Goal: find text in the document that is open right now, incrementally,
with the options the owner asked for: plain or regular-expression
pattern, case sensitivity, and whole word. This is the first search a
reader reaches for, and it is the layer the rest of the track builds
on: the same matching function and the same options later drive
project search and the filtered-lines view.

Phase: 3
Depends on: core/milestone-2, nav/milestone-1, markdown/milestone-2.

Demo:
```
codeless ctl doc.open path=idea-review.md
codeless ctl search.start pattern=markless case=smart
codeless ctl search.next
codeless ctl search.matches | jq '.matches | length'
codeless ctl search.abort            # back where we started
```

## Design notes (apply to all stories)

- Options across every command here: `mode = plain | regex`; `case =
  sensitive | insensitive | smart`; `word = true | false`.
- Smart case is insensitive unless the pattern itself contains an
  upper-case letter; typing an upper-case letter is what asks for case
  sensitivity, so there is no separate flag to remember.
- An invalid regular expression is error -32602 with the byte offset
  of the fault, except while a search is live: `search.update` treats
  an invalid pattern as "not finished typing yet," keeps the last
  valid pattern's matches in effect, and does not error.
- Matching searches the visible window first and the rest of the
  document after, so the first match on a large file shows without
  delay, per the approach in `docs/research/code-intelligence.md`
  section 7.
- Wrapping around the start or end of the document is reported in the
  result (`wrapped: true`), so a client can tell the reader.
- `text.search` is the layer-1 primitive behind all of this: a pure
  query over one file with no session, usable directly from a script.
- `codeless-search` may depend only on `text` and `fs` (never `model`
  or `nav`), per the crate dependency table in `docs/architecture.md`.
  Where a story needs `Document`/`Block`/`Link` types
  (`filter-lines`) or a navigation `Location` (`search-session`), that
  composition happens in the command handlers under
  `codeless-core/src/commands/search.rs`, not inside the
  `codeless-search` crate itself.

## Stories

* [x] [Matching](milestone-1-in-document/matcher.md) — 5 pts
* [x] [Incremental search session](milestone-1-in-document/search-session.md) — 5 pts
* [x] [Next and previous match](milestone-1-in-document/next-and-previous.md) — 3 pts
* [x] [Matches for highlighting](milestone-1-in-document/matches.md) — 2 pts
* [x] [Show only matching lines](milestone-1-in-document/filter-lines.md) — 3 pts

From Andreas using the search (2026-10-17):

* [ ] [The next match is highlighted](milestone-1-in-document/next-shows-matches.md) — 2 pts

Total: 20 pts
