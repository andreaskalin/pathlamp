# Piped colour stays colour

As a reader who pipes coloured output into codeless
I want the colours to stay after more text arrives
so that `git log --color | codeless` and `PAGER=codeless man ls` look
as they do in `less -R`.

## Refinement

* **Found** in release 1's demo with Andreas (2026-10-31, kitty →
  zellij → bash): the colours of `git log --color | codeless` and of
  `PAGER=codeless man ls` "flicker and disappear"; the screen then
  shows `^[[33mcommit …^[[m` and `^[[4mLS^[[24m(1)`.
* **Cause** (found by the orchestrator in the code): standard input is
  read as a stream. On the first chunk, `stream_parse` calls
  `parse_text` (`crates/codeless-core/src/commands/doc.rs`), which sees
  SGR (`codeless_source::has_sgr`) and parses with `parse_ansi`, and
  records the result's `DocumentKind` with `Stream::set_kind`. Coloured
  input has no kind of its own (it is text), so every later
  `doc.reload path=-` goes through `parse_as(kind, …)`, whose text arm
  is `Document::from_text`: the escapes become sanitised visible text.
  It shows as soon as text arrives after the first chunk (the stream is
  reloaded, debounced 100 ms); input that fits in the first chunk is
  not affected, which is why tests and a short `git log` pass.
* **The fix:** what the stream records must say "coloured text"
  (parse with `parse_ansi` again), not only the `DocumentKind`. One
  way: the stream keeps how it parsed (markdown, source, coloured,
  plain) rather than a kind; another: `parse_as` for text checks
  `has_sgr`. The implementer picks the smaller change that keeps "the
  kind found on the first text is not looked for again" for markdown
  and source, and says which in "As built". Check the other places
  that re-parse a document by its kind (`doc.reload` of a file, the
  table and source thresholds) for the same loss.
* Test first: a `red:` commit with a command-level test (a session
  with a change poster, a stream whose first chunk has SGR, more text
  with SGR after it, `doc.reload path=-`, then the document's spans
  still carry the colours and no text holds `\x1b` or `^[`), and a
  black-box one through the real binary in the PTY harness if the
  existing stdin tests make that cheap (two writes to the pipe with a
  pause between).
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] A stream whose first chunk is coloured keeps its colours after
      a reload that adds coloured text; the reloaded document holds no
      escape character as text (command level).
- [x] The same through the real binary: coloured text written to the
      pipe in two parts, with a pause, is shown in colour after the
      second part (PTY harness), if the stdin tests make it cheap;
      otherwise say why in "As built".
- [x] A stream that starts as markdown or source still reloads as that
      kind (the existing tests pass).

## As built (2026-11-01)

* The loss was in `parse_as` (`commands/doc.rs`), which re-parses a
  stream by the kind found at its start. Coloured text has no kind of
  its own (it is text), so a reload parsed it as plain text. A text
  stream is now parsed as coloured when its text has SGR. Markdown and
  source streams reload as before.
* The other places that re-parse were checked: `parse_as` serves only
  standard input. `doc.reload` of a file goes through `parse`, which
  looks for SGR itself.
* The test (`stdin_streaming.rs`) writes coloured text to the stream in
  two parts, reloads and reads the screen through `view.render`: both
  lines are there and no escape shows as text. No PTY test: the
  screen test covers the same path. The orchestrator checked the
  colours by hand in tmux with the debug binary: a stream sending a
  yellow line, then a red one after two seconds, and `git log --color`
  (the demo's case), both shown in colour with no `^[`.

## Execution notes

* **Crates:** codeless-core (`commands/doc.rs`, `stream.rs`),
  codeless (tests).
* **Commands:** none new.
* **Depends on:** none.
* **Model:** sonnet.
