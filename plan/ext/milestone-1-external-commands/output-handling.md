# Handling output

As a script author
I want my command's output, exit status and standard error handled
predictably
so that a working script behaves the same whether it prints commands,
a status message, or nothing at all.

## Refinement

* `stdout = "commands"`: each output line is either a command string
  (the same syntax a key binding or `codeless ctl` accepts) or a
  JSON-RPC request; each is dispatched in order as it arrives. A line
  that is neither valid JSON-RPC nor a parseable command string is
  reported as an error-level message and the remaining lines still
  run — one bad line does not stop the batch, per the milestone's
  design note.
* `stdout = "status"`: the whole of stdout, trimmed, is shown as a
  status-line message; it is never parsed as commands.
* `stdout = "ignore"`: stdout is discarded. It is still captured up to
  a bounded size internally for diagnostics, but never shown or
  executed.
* Exit status: a nonzero exit is reported as an error-level status
  message, distinct from a zero-exit `status`-mode message, regardless
  of the `stdout` mode. A `commands`-mode command that both exits
  nonzero and printed valid commands still runs those commands — the
  two are independent.
* Standard error is always shown as a message when non-empty,
  independent of `stdout`'s mode; it is the one channel that is never
  "ignored," so a script always has a way to report a problem.
* Applies to all three modes from the earlier stories. A `foreground`
  command's stdout/stderr are captured after the terminal is restored,
  not interleaved with the child's own screen output.

## Acceptance criteria

- [ ] A `stdout = "commands"` fixture command that prints two valid
      command lines causes both to run, in the order printed (observed
      via two `nav.goto` calls landing at two locations in order).
- [ ] A `stdout = "commands"` fixture that prints one invalid line
      between two valid ones still runs both valid lines; the invalid
      line produces an error-level message naming it.
- [ ] A `stdout = "status"` fixture command's trimmed stdout appears as
      the status message, and is not dispatched as a command even when
      it happens to look like one.
- [ ] A `stdout = "ignore"` fixture command's stdout produces no status
      message and no dispatched command.
- [ ] A fixture command that exits 1 and writes to stderr shows the
      stderr text as an error-level message regardless of its `stdout`
      mode.

## Execution notes

* **Crates:** codeless-ext, codeless-command.
* **Commands:** none new.
* **Depends on:** context-passing.
* **Model:** sonnet.
