# Coloured input

As a reader
I want SGR colour sequences already present in piped input, like
`git diff --color`, turned into styles, with everything else
stripped
so that coloured tool output looks right and can never sneak an
escape sequence to my terminal.

## Refinement

* Input already containing ANSI escape sequences (`git diff --color
  | codeless -`, `man foo | codeless -`) is parsed, not sanitised
  away wholesale: SGR (`ESC [ … m`) sequences become styled spans —
  bold, colour, underline and so on — mapped onto the same abstract
  style machinery the `themes` story already defines. Every other
  escape sequence is sanitised, per the hard rule that a viewed file
  must never be able to send an escape sequence to the terminal.
* This is a distinct input path from markdown parsing: content
  recognised as containing SGR sequences (via the `stdin-input`
  story's content-based kind detection) is routed through an
  ANSI-to-spans parser rather than comrak, producing `line` blocks
  with styled spans — the same shape already used for source files
  in the document model.
* SGR colour codes map to the same abstract style representation the
  `themes` story defines (foreground colour, bold, underline), not
  to raw ANSI codes carried through verbatim, so degradation still
  happens exactly once, later, in `codeless-term`.
* Non-SGR sequences (cursor movement, OSC, DCS, anything else) are
  stripped entirely, never passed through and never rendered as
  visible text.
* A malformed or truncated escape sequence (a stray `ESC` with no
  valid terminator) does not panic; the rest of the line still
  renders.

## Acceptance criteria

- [ ] Piping `git diff --color`-style output (a fixture with SGR
      colour and bold sequences) produces styled spans whose colour
      and bold state match the source SGR codes.
- [ ] A non-SGR escape sequence (a cursor-movement or OSC sequence)
      in the input produces no escape bytes and no visible artefact
      in the rendered output.
- [ ] Property test: no escape sequence present in the input reaches
      the rendered output unchanged — every input escape sequence is
      either represented purely as a span style or absent from the
      output text.
- [ ] A malformed SGR sequence (an unterminated `ESC [`) does not
      panic; the rest of the line still renders.
- [ ] Rendering ANSI-coloured input through `codeless render
      --color=never` keeps bold/underline styling mapped from SGR
      while suppressing colour, consistent with the `render-ansi`
      story's `NO_COLOR` behaviour.

## Execution notes

* **Crates:** codeless-markdown, codeless-model, codeless-theme.
* **Commands:** none.
* **Depends on:** stdin-input, markdown/milestone-4.
* **Model:** sonnet.
