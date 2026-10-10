# Milestone 1 — Key model

Goal: keys, sequences, contexts and layers as a pure library, testable
without a terminal. By the end of this milestone `codeless-keymap` can
turn a stream of key notation into a resolved command string with a
count and an origin, for any context, with nothing behind it but data
supplied by the caller — no profile content yet, that is milestone 2.

Phase: 1
Depends on: core/milestone-1.

Demo:
```
codeless run keys.effective context=document | jq -r '.bindings[] | "\(.keys)\t\(.command)\t\(.origin)"'
```

## Design notes (apply to all stories)

* Notation: `j`, `G`, `space`, `enter`, `esc`, `tab`, `ctrl-o`,
  `alt-left`, `f1`; sequences are keys separated by spaces (`g g`,
  `ctrl-x o`).
* Canonicalisation on parse: `ctrl-i` → `tab`, `ctrl-m` → `enter`,
  `ctrl-[` → `esc`. `ctrl-h` and `backspace` stay distinct keys, but
  the milestone-2 lint requires them bound to the same command
  wherever either is bound.
* Counts are part of the model: `5 j`, `50 %`. A count is passed to
  the resolved command as its `count` parameter.
* A prefix that is also a complete binding resolves by timeout. An esc
  followed by a key is ambiguous with an alt chord; the timeout is
  configurable, about 50 ms locally and 100 ms or more remotely.
* Contexts: `document`, `toc`, `dir`, `results`, `prompt`, `hints`,
  `select`. A context may fall through to `document` for keys it does
  not bind; `prompt`, `hints` and `select` do not fall through, so
  typing text or a hint label never triggers a document command.
* The library is pure. It turns key events into command strings. It
  does not read the terminal.

## Stories

* [x] [Key notation](milestone-1-key-model/notation.md) — 3 pts
* [x] [Key sequences and counts](milestone-1-key-model/sequences.md) — 5 pts
* [x] [Contexts](milestone-1-key-model/contexts.md) — 3 pts
* [x] [Layers](milestone-1-key-model/layers.md) — 5 pts
* [x] [Feeding keys for tests](milestone-1-key-model/feed.md) — 2 pts
* [ ] [A digit typed where text is typed is a digit](milestone-1-key-model/digits-in-text-contexts.md) — 2 pts (bug, 2026-10-10)

Total: 20 pts
