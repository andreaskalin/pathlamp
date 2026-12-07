# Adapters for kitty and wezterm

As a reader whose agent runs in a kitty window or a wezterm pane
I want the same send to reach it
so that sending does not depend on a multiplexer.

Split out of [Adapters for terminals](send-adapters.md) on
2026-11-15, when that story came to 9 points. Everything general is
that story's: the `[send]` table, `Body` (the one place the text is
made safe), the calls as pure functions, `run_calls`, the limit and
the errors. This story adds two tools to them.

## Refinement

* `[send.kitty] match = "id:7"` with an optional `to =
  "unix:/path"`, and `[send.wezterm] pane_id = 7`, each with `submit
  = false`.
* kitty: `kitten @ [--to ADDR] send-text --match MATCH
  --bracketed-paste enable --stdin`, the body on the input. `kitten
  @ send-text --help` (kitty 0.32.2, on this machine) says that text
  from `--stdin` "is sent as is, not interpreted for escapes", and
  that `--bracketed-paste` is `disable` unless given: the call of
  2026-10-28 had no such flag and would have typed every line break
  as an Enter. `enable` and not `auto`, so that the text is marked
  whatever the window's program has asked for (milestone question
  6). Submit: `kitten @ [--to ADDR] send-text --match MATCH --stdin`
  with a carriage return on the input.
* kitty is reached over a socket only. Without `--to` and without
  `KITTY_LISTEN_ON`, `kitten` talks to its controlling terminal: it
  would write its request into the terminal codeless draws on and
  wait for the answer on the input codeless reads, from a process
  group in the background. So with neither `to` in the table nor
  `KITTY_LISTEN_ON` in the environment the command refuses and
  starts nothing (milestone question 5). With `KITTY_LISTEN_ON` set
  and no `to`, no `--to` is passed; `kitten` reads the variable.
* `--match` sends to every window that matches. The documentation
  shows `id:N` (`KITTY_WINDOW_ID` in the agent's window, or `kitten
  @ ls`) and says that a title pattern can match more than one.
* wezterm: `wezterm cli send-text --pane-id N`, the body on the
  input (a paste unless `--no-paste`); submit `wezterm cli send-text
  --no-paste --pane-id N` with a carriage return on the input. The
  spellings are taken from `wezterm cli send-text --help` as
  wezterm's documentation prints it: wezterm is not on this machine.
* Out of scope: kitty's `--password`; a real kitty or wezterm in the
  suite (a kitty needs a display, and there is no wezterm here).

## Adjusted (2026-11-15, against the code)

* **Files touched:** `crates/codeless-ext/src/send.rs` (two tools:
  their tables and calls), `crates/codeless-core/src/commands/send.rs`
  (two commands, the lookup of `KITTY_LISTEN_ON` through a slot a
  test can replace, as `EditorEnv` in `commands/editor.rs`),
  `commands/user.rs` (`SHIPPED`), tests under
  `crates/codeless-ext/tests/`, `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (kitty and
  wezterm in "Sending to a terminal": kitty's prerequisites, the
  socket, `id:N`; that wezterm is untried on a real one).
* **Split roles:** none. The text is `Body`, made in send-adapters;
  this story adds no way around it, and the property of the calls
  (the body once and whole, the target one argument) is extended to
  the two tools, not rewritten. The orchestrator reviews the diff
  for that.
* **Points:** 3.
* **Model:** sonnet.

## Acceptance criteria

- [x] With `[send.kitty] match = "id:7"` and `to =
      "unix:/tmp/kitty"`, the stub `kitten` is called as `@ --to
      unix:/tmp/kitty send-text --match id:7 --bracketed-paste
      enable --stdin` with the body on its input and nothing else;
      with no `to` and `KITTY_LISTEN_ON` set, the same without
      `--to`.
- [x] With neither, `user.send_kitty` is 1004 `send.kitty_no_socket`,
      its message naming `to` and `KITTY_LISTEN_ON`, and the stub is
      not called.
- [x] With `[send.wezterm] pane_id = 7`, the stub `wezterm` is called
      as `cli send-text --pane-id 7` with the body on its input; a
      `pane_id` that is not a number is a configuration issue.
- [x] With `submit = true` a second call follows for each: `kitten @
      … send-text --match id:7 --stdin`, and `wezterm cli send-text
      --no-paste --pane-id 7`, each with one carriage return on its
      input; with `submit = false` none.
- [x] The property test of the calls in send-adapters covers the
      two tools: the body once and whole on one call's input, the
      target one argument after its flag. The body a stub receives
      for `text="a\u{1b}b"` is `a^[b`.
- [x] `user.send target=kitty` reaches the stub `kitten`, and
      `rpc.discover` lists `kitty` and `wezterm` among `user.send`'s
      targets when they are configured.
- [x] A declaration `[commands.send_kitty]` replaces the shipped
      command.
- [x] The documentation names kitty's prerequisites
      (`allow_remote_control` or `remote_control_password`,
      `listen_on` or `--listen-on`), says that a match can reach
      more than one window, and says that the wezterm adapter was
      not tried on a real wezterm until someone has.

## Execution notes

* **Crates:** codeless-ext, codeless-core.
* **Commands:** adds user.send_kitty, user.send_wezterm.
* **Depends on:** send-adapters and send-ui (merged); milestone
  questions 5 and 6; the orchestrator's contract rows. ⚠️ Andreas's
  check of kitty remote control blocks the merge, not the dispatch.
* **Model:** sonnet.

## As built (2026-12-07)

* `Tool::{Kitty, Wezterm}`, `calls_to(…, socket)` and
  `Targets::socket`; `Target` and `calls` are unchanged. The silent
  skip of `[send.kitty]` and `[send.wezterm]` is gone.
* A `to` that is not a string, is empty or starts with `-` is an issue
  and leaves kitty without a target (else a send would go to
  `KITTY_LISTEN_ON`'s socket unasked). An empty `KITTY_LISTEN_ON`
  counts as unset. wezterm's `pane_id` is a TOML integer of 0 or more,
  or a digit string.
* `SendEnv` (core), modelled on `EditorEnv`, replaces the
  `KITTY_LISTEN_ON` lookup in tests.
* `Scratch::codeless` in `crates/codeless/tests/send.rs` removes
  `KITTY_LISTEN_ON`, so a reader's own kitty cannot reach the stubs:
  an edit to an existing test helper, kept with Andreas's leave
  (2026-12-07).
* `crates/codeless/tests/query.rs` fails when the checkout's path
  contains "kitty" (the status line shows it): release 2
  query-test-path-independent. Verified from a worktree path without
  it.
* ⚠️ Merged before Andreas's check on a real kitty, at his word
  (2026-12-07); his result goes here.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 2 of 2.
