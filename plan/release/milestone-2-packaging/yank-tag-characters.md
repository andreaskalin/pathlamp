# Copied text holds no hidden tag characters

As a reader who copies from a document into an agent's prompt
I want text with invisible tag characters refused by the copy
so that hidden instructions are never pasted along with what I see.

## Refinement

* **Found 2026-12-05** by sanitise-line's implementer: the clipboard
  check (`crates/codeless-tui/src/yank.rs` `forbidden`) refuses C0, DEL,
  C1 and bidi controls but not the tag characters U+E0000–U+E007F.
  Those are invisible and are the carrier of "ASCII smuggling" into
  language models, so a copy that pastes into an agent's prompt is the
  case that matters most. (HANDOFF's "known, not yet a story" list
  named `yank.rs`.)
* The rule stays the clipboard's own (tab and line ends allowed, a
  refusal naming the code point, never the character), built on
  `codeless_text::is_unsafe` instead of a list of its own: a character
  `is_unsafe` names, other than tab and the line ends the rule allows,
  is refused. ext 3's send replaces tag characters with U+FFFD instead
  (P86); a copy refuses, as it does for every other character it
  cannot copy as it is.
* **Split roles:** yes (sanitising). **Points:** 1. **Model:** sonnet
  for both.

## Acceptance criteria

- [x] A yank of text that holds U+E0041 and is not sanitised before
      the copy (a link target, a location's file name) is refused with
      1003 `sel.unsafe_text` naming `U+E0041`, and nothing reaches the
      clipboard (the stub clipboard records none). A selection or a
      line is not refused: it is copied from `doc.text`, which already
      shows a tag character as U+FFFD, so what is copied is what is
      seen (adjusted 2026-12-06 by the red step, which found it).
- [x] Tab, LF and CRLF in a multi-line copy still copy; a bidi mark
      (U+200E) still copies, as `is_unsafe` allows it.

## Execution notes

* **Files:** `crates/codeless-tui/src/yank.rs`, tests.
* **Depends on:** sanitise-line (`is_unsafe`).

## As built

`forbidden` in `crates/codeless-tui/src/yank.rs` refuses what
`codeless_text::is_unsafe` names, tag characters among them; tab is
always allowed, and a line end (LF, or CR before LF) only where the
copy may hold lines. The red step (one agent) found that a selection
and a line are copied from `doc.text`, which already shows a tag
character as U+FFFD, so the refusal is tested where the text is not
sanitised: a link target and a location's file name. The implementer
(a second agent) changed no test; neither oracle of the copy rule
needed a change.
