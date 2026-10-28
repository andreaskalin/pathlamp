# Recipe: an agent hook that drives codeless

As a reviewer of agent-written code
I want an agent that supports hooks to tell codeless directly where it
just edited
so that following is exact and immediate, without waiting on a
filesystem watcher.

## Refinement

* Documents and ships a recipe for agents with a hook mechanism (this
  track's research uses Claude Code as the running example throughout):
  a small script the agent runs after each file edit, calling
  `codeless ctl nav.goto path=<file> line=<line>` — an existing
  layer-2 command, not a new one.
* This is the alternative to change-feed/follow-mode for agents that
  cooperate directly: no filesystem watching, no debounce, and the jump
  lands exactly on the edited line rather than wherever the watcher's
  coarser location lands.
* The recipe script reads the agent's own hook payload (file path and,
  where the agent provides it, a line number) and resolves
  `$CODELESS_SOCKET`/`$CODELESS_SESSION` the same way any external
  command does, so it works whether the agent runs alongside codeless
  in the same shell session or in another pane of the same multiplexer.
* Out of scope: the hook payload format for any specific agent beyond
  what the documented recipe assumes; each agent's own hook system is
  called out in the docs as unverified beyond that assumption.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** `nav.goto path= line=`
  (`crates/codeless-core/src/commands/nav.rs`) opens any readable
  file (`resolve_path`, `load`), a binary one failing with 1003
  `fs.binary_file`; it has no "outside the project root" refusal, so
  the criterion that relied on one is replaced. `codeless ctl`
  (`crates/codeless/src/ctl.rs`) finds the session by `--socket`,
  `--session`, `CODELESS_SOCKET`, else the only session running: an
  agent's hook is not a child of codeless, so the last rule is what
  the recipe relies on, and the documentation says to set
  `CODELESS_SOCKET` or `--session` when more than one runs. The
  line: Claude Code's `Edit` payload has `old_string` and
  `new_string`, no line; the script finds the first line of
  `new_string` in the file (`grep -nF -m1`) and goes there, else to
  line 1. The script is POSIX `sh` with `jq` for the JSON; the
  documentation says so. Shipping is question 5 of the milestone: a
  file in the repository, shown in the documentation, run by the
  suite.
* **What the story got wrong or left open.** The 1003 criterion
  (above); "exits non-zero" is "exits 0 and does nothing" for every
  failure, since a hook that fails shows as an error in the agent;
  "where the agent provides a line" is "found from the new text".
  The ⚠️: the payload's shape (`PostToolUse` on `Edit`, `Write`,
  `MultiEdit`; `tool_input.file_path`) is what the recipe assumes
  and Andreas checks on his Claude Code.
* **Files touched:** `scripts/recipes/follow-claude-code.sh` (new),
  `docs/configuration.md` (the recipe in "Following an agent": the
  script in full, the hook configuration for Claude Code, `jq`,
  several sessions), a test under `crates/codeless/tests/`.
* **Split roles:** none; the path goes to `codeless ctl` as one
  argument, never through `eval` or an unquoted expansion, which the
  review checks.
* **Points 3 → 2**: a script, a section and two tests.
* **Model:** sonnet.

## Acceptance criteria

- [ ] The recipe script, given a fixture payload naming a file and a
      new text on stdin, runs `codeless ctl nav.goto` with that path
      and the line where the text starts, as one parameter value
      each (a stub `codeless` on `PATH` captures the arguments).
- [ ] Against a running `codeless serve --headless` session, the
      script moves the session's current location to the given file
      and line (`nav.history` shows the new entry), exercised through
      `codeless ctl`.
- [ ] A payload without a file path, or naming a file that does not
      exist, makes the script exit 0 with no call; a `nav.goto` that
      fails (a binary file, 1003 `fs.binary_file`) leaves the script's
      exit status 0 too, so the agent is never blocked by the viewer.
- [ ] The recipe works with no `user.follow`/`user.changes` state
      active, proving it needs neither of the other stories at
      runtime.

## Execution notes

* **Crates:** none (a script under `scripts/recipes/`, documentation
  and a test).
* **Commands:** none (uses nav.goto, already in the catalogue).
* **Depends on:** none within this milestone; usable independently of
  change-feed and follow-mode.
* **Model:** sonnet.
