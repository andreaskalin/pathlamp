# Sanitise file content

As a reader
I want every viewed file's raw control and escape sequences rendered
visibly instead of executed
so that opening a hostile file in codeless can never send commands to
my terminal.

## Refinement

* This is a security requirement, stated as a hard rule in
  `CLAUDE.md`: "file content is sanitised before it reaches the
  terminal" and "only `codeless-term` writes escape sequences." This
  function produces sanitised *text*; it never itself writes to a
  terminal.
* C0 controls (0x00-0x1F excluding tab and newline) and the C1 control
  range are rendered visibly rather than passed through: as a caret
  form (`^[` for ESC, `^A` for 0x01, and so on) or as `U+FFFD` where a
  caret form is not defined. Tabs and newlines are left alone here;
  they are handled by layout and tab expansion, not by sanitising.
* ESC (0x1B) specifically is always rendered visibly, since it is the
  byte that begins every escape sequence a terminal would otherwise
  interpret.
* Bidi override characters (`U+202A`-`U+202E`, `U+2066`-`U+2069`) are
  rendered visibly rather than passed through, since a hostile file
  could otherwise use them to make displayed text misleading (the
  "trojan source" class of attack).
* This function operates on already-decoded text from `TextStore`
  (which has already handled invalid UTF-8); it does not re-do UTF-8
  decoding.
* The sanitised output preserves the original text's length
  relationship closely enough that source ranges computed before
  sanitising still make sense after it (each dangerous character
  becomes a fixed-width visible replacement, not a variable-length
  one).
* Property test: for arbitrary byte input decoded through
  `TextStore` and then sanitised, the output contains no raw ESC
  byte, no C1 control character, and no bidi override character.

## Acceptance criteria

- [ ] Sanitising a string containing ESC (0x1B) yields `^[` (or the
      project's chosen caret form) in the output, and the raw ESC byte
      is absent from the result.
- [ ] Sanitising a string containing a C1 control character (for
      example 0x9B, CSI in the C1 range) yields a visible replacement,
      not the raw byte.
- [ ] Sanitising a string containing `U+202E` (right-to-left override)
      yields a visible replacement, not the raw character.
- [ ] Tab (0x09) and newline (0x0A) pass through sanitising unchanged.
- [ ] Sanitising the milestone-0 "hostile" fixture (escape sequences
      and bidi overrides) produces output containing none of the
      targeted byte or character classes, checked programmatically.
- [ ] Property test: for arbitrary byte input from the fixture
      corpus, the sanitised output contains no ESC, no C1 control and
      no bidi override character, run via `proptest`.

## Execution notes

* **Crates:** codeless-text.
* **Commands:** none.
* **Depends on:** none within this milestone.
* **Model:** opus.
