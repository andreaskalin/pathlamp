# Plain output when not a terminal

As a script author
I want codeless to just print rendered content when its output isn't
a terminal
so that `codeless README.md | head` or piping into another tool works
like any other well-behaved Unix command, with no interactive UI
getting in the way.

## Refinement

* Tier D applies whenever standard output is not a tty, or
  `TERM=dumb` is set, matching the `render` row of the process-model
  table in `architecture.md`: codeless behaves like `cat` with
  rendering — it writes the fully rendered document to stdout and
  exits, with no alternate screen, no raw mode, no terminal queries,
  and no interaction of any kind.
* Detection reuses `Caps` from `env-caps`/`query-engine`: a `Caps`
  resolved to tier D (no tty, or `TERM=dumb`) is what selects this
  code path, so there is one detection mechanism, not a special case
  duplicated in the CLI's argument parsing.
* `--color=always` (as in the milestone demo,
  `TERM=vt100 codeless render README.md --color=always`) forces ANSI
  output even when the automatic detection would otherwise produce
  plain text, for callers who want colour in a pipeline (for example
  piping into `less -R`). Without it, tier D output has no escape
  sequences at all.
* No terminal is entered at all in this path: `enter()`/`leave()` from
  `lifecycle` are never called, so there is nothing to restore and no
  risk of leaving a non-terminal stream in an unexpected state.
* Out of scope: the interactive fallback UI for tier C (`tier-c`);
  tier D has no UI whatsoever, interactive or degraded.

## Acceptance criteria

- [ ] `codeless README.md | head` (stdout piped) produces the
      rendered document as plain text with no escape sequences,
      verified on the captured bytes.
- [ ] `TERM=dumb codeless README.md`, run with stdout attached to a
      real tty, produces the same plain output as the piped case
      (verified by the harness, which controls the PTY's `TERM`).
- [ ] `TERM=vt100 codeless render README.md --color=always` produces
      ANSI colour codes even though the default tier-D path would
      otherwise omit them.
- [ ] Tier-D output exits with status 0 and does not hang waiting for
      any key or terminal reply.
- [ ] No query bytes (DA1 or otherwise) are written to the PTY under
      tier D, verified by the harness.

## Execution notes

* **Crates:** codeless-term, codeless (mode selection), codeless-core.
* **Commands:** none.
* **Depends on:** term/milestone-2.
* **Model:** sonnet.
