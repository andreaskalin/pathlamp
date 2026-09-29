# Key notation

As an implementer of a later story
I want a single, canonical parser and formatter for key notation
so that every other story in this track works with one unambiguous
representation of a key instead of re-parsing strings.

## Refinement

* Grammar covers single keys (`j`, `G`, `space`, `enter`, `esc`, `tab`,
  `f1`, `backspace`) and modified keys (`ctrl-o`, `alt-left`). This
  story parses and formats one key at a time; splitting a
  space-separated sequence string into a list of keys is the
  `sequences` story's job, not this one's.
* Parsing produces a `Key`: a base key plus a modifier set (`ctrl`,
  `alt`). Shift is not a separate modifier for printable characters —
  `G` is its own key, not `shift-g`.
* Canonicalisation on parse: `ctrl-i` → `tab`, `ctrl-m` → `enter`,
  `ctrl-[` → `esc`. These are the identical-byte cases from
  `docs/research/terminal-compatibility.md` section 0's "Keys to avoid
  or double-bind" table; a canonicalised key must never format back to
  its Ctrl spelling.
* `ctrl-h` and `backspace` are kept distinct here — they really are
  different bytes (0x08 vs 0x7F) even though terminals disagree on
  which one Backspace sends. Merging them is wrong; the milestone-2
  lint instead requires both bound to the same command.
* Format is the exact inverse of parse for a key's canonical spelling;
  round-tripping a non-canonical alias (e.g. formatting never needs to
  reproduce `ctrl-i` from a `tab` key) is not required.
* Malformed notation (unknown key name, trailing modifier separator,
  empty string) is a parse error, never a panic.
* Out of scope: sequences, counts, contexts and layering — this story
  only covers one key's notation.

## Acceptance criteria

- [ ] `parse("ctrl-i")` and `parse("tab")` return the same `Key`.
- [ ] `format(parse("ctrl-i"))` returns `"tab"`, never `"ctrl-i"`.
- [ ] `parse("ctrl-m") == parse("enter")` and
      `parse("ctrl-[") == parse("esc")`.
- [ ] `parse("ctrl-h") != parse("backspace")`.
- [ ] `parse("ctl-j")` (unknown modifier spelling) returns an error,
      not a panic.
- [ ] Property test: for every canonical `Key` k,
      `parse(format(k)) == k`.

## Execution notes

* **Crates:** codeless-keymap.
* **Commands:** none.
* **Depends on:** none.
* **Model:** sonnet.
