# Pager mode

As a reader
I want codeless to behave correctly when invoked as `$PAGER`,
`MANPAGER` or git's pager
so that I can set it once and have `git log`, `git diff`, `man` and
any other pager-driven tool use it without special-casing each one.

## Refinement

* Adds `-F`, `-X` and `-R` flags, matching `less`: `-F` quits at once
  (content stays in normal scrollback) if it fits on one screen,
  instead of the full-screen view; `-X` disables the alternate-screen
  switch on exit, so output stays visible after codeless quits; `-R`
  passes raw ANSI colour/style escapes through instead of escaping
  them as text.
* Reads from standard input when no file is given and stdin is not a
  tty — what makes `git log --color | codeless` and `PAGER` invocation
  work, since both pipe content on stdin rather than naming a file.
* Input already carrying ANSI SGR sequences (`-R`, and any `--color`
  output) converts to the document model's styles directly, not
  through `codeless-highlight` a second time — double highlighting
  would waste the start-up budget and could conflict with colours the
  source tool chose deliberately.
* Recognises a `CODELESS` environment variable, analogous to `less`'s
  `LESS`, carrying default flags applied unless overridden on the
  command line — what lets `PAGER=codeless` and `MANPAGER=codeless`
  work with preferred defaults set once in the shell.
* Honouring `LESSOPEN` is deliberately out of scope: the research
  notes it "has security history," and the read-only, zero-config
  stance does not need it.
* When stdout is not a tty, or `TERM=dumb`, codeless writes plain
  output like `cat` instead of entering pager mode — this story wires
  that check into the pager entry point; the general tier-D behaviour
  is a `term`-track contract this story relies on, not duplicates.

## Acceptance criteria

- [ ] `git log --color | codeless` (simulated with a fixture ANSI
      stream on stdin) renders the existing colours as styles, with
      no `token.*` classes applied on top of the ANSI-derived spans.
- [ ] `codeless -R` given a fixture file containing raw ANSI escape
      sequences shows those colours; without `-R`, the same file's
      escape bytes are shown as sanitised text, not interpreted.
- [ ] `codeless -X` leaves rendered content on the terminal's normal
      screen after exit, verified in a PTY test by checking the
      screen buffer is not the alternate screen after the process
      exits.
- [ ] `CODELESS="-R" codeless` with no other flags behaves as if `-R`
      were passed on the command line, exercised through the binary's
      argument parsing.
- [ ] With stdout redirected to a non-tty, `codeless <fixture-file>`
      writes the file's plain content to stdout and exits 0.

## Execution notes

* **Crates:** codeless, codeless-term.
* **Commands:** none (CLI argument handling in the binary crate).
* **Depends on:** none.
* **Model:** sonnet.
