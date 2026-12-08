# The pane a viewer sends to

As a reader with several viewers and several agents
I want to tell each running viewer which pane it sends to
so that a send never lands in whatever pane happens to have a number
I once wrote into a file.

## Refinement

* **Background.** `user.send` pastes the selection, wrapped in an
  instruction, into another terminal pane. Until now the pane was
  named in `config.toml` (`[send.zellij] pane_id`, `[send.tmux] pane`,
  `[send.wezterm] pane_id`, `[send.kitty] match`). That file is shared
  by every viewer, and a pane id is a fact about one viewer and one
  agent pane while both live. zellij numbers panes per session, so
  `terminal_3` is a different program in each session, and a stale id
  does not fail: the text arrives in whatever has that number, and
  with `submit = true` it runs there.
* **Decided** (P92 in `docs/decisions.md`, Andreas, 2026-12-08): the
  pane leaves the configuration file. It is chosen for the running
  viewer, with a `pane` parameter for a single send; no pane chosen is
  an error, never a guess. The name `user.send_pane` is tentative
  (Andreas has not used the commands much yet).
* **`user.send_pane tool= pane=`** sets the pane of one tool for this
  session. It is kept in memory beside the last used target and
  template, never on disk, and is gone when the viewer quits. Setting
  it again replaces it. With no parameters the command reports the
  pane of every tool that has one. `tool` alone reports that tool.
* **`pane?` on a send.** `user.send` and the four adapters
  (`user.send_zellij`, `user.send_tmux`, `user.send_kitty`,
  `user.send_wezterm`) take `pane?`: where this one send goes. It
  does not change what `user.send_pane` set. For scripts, and for a
  reader with two agents beside one viewer.
* **What a pane is, per tool**, as today: zellij `terminal_N`,
  `plugin_N` or `N`; tmux what `-t` takes; wezterm a number; kitty a
  `--match` expression. The checks the configuration made are made on
  the parameter: a value that starts with `-`, an empty one, one with
  a control character and a zellij id of another shape are 1001
  (`send.invalid_pane`), and nothing is set or sent.
* **The configuration tables keep `submit`** (and kitty's `to`, the
  socket). A tool needs no table at all: without one, `submit` is
  false. `pane_id`, `pane` and `match` are no longer keys of a
  `[send.<tool>]` table; nothing detects them specially (Andreas,
  2026-12-08: codeless is not released, so no configuration file has
  them), and one is reported as any unknown key is.
* **kitty's `match` leaves the file too.** It could be argued to be a
  rule and not an id (`cmdline:claude`). It goes for three reasons:
  the usual value is `id:N`, which goes stale as any pane id; a
  pattern in a shared file gives every viewer the same windows, and
  kitty sends to every window a pattern matches; and one rule for all
  four tools ("no file names where text goes") is the one a reader
  can remember. A kitty user gives the expression to `user.send_pane`.
* **Which tool a plain `user.send` uses**: `target` given, else the
  tool of the last send of this session, else the only tool with a
  pane set, else 1004 `send.no_target` with the tools that have a
  pane in `data.targets`. The schema of `target` enumerates the four
  tools; it no longer depends on the configuration.
* **No pane is an error.** A send to a tool with no pane set and no
  `pane` given is 1004 `send.no_target`; the message names
  `user.send_pane`, and nothing is started.
* **Where the value may come from.** A command: a key, the prompt,
  `codeless ctl`, a hook of the reader's own configuration. Never a
  file being read; nothing a document holds reaches this command.
* **The recipe.** The section "Sending to Claude Code" of
  `docs/configuration.md` (story agent-recipe) starts with finding the
  pane (`zellij action list-panes` in any shell of the session) and
  `:user.send_pane tool=zellij pane=terminal_N`; its configuration
  block holds `submit` only. The section "Sending to a terminal" is
  rewritten the same way.
* **Out of scope:** listing the panes and checking a pane before a
  send (send-panes-zellij, send-panes-tmux); another zellij session
  than the viewer's own.
* **Split roles:** none. What is sent is unchanged (`Body`), and the
  checks on a pane are the existing ones, moved from the
  configuration to the parameter. **Points:** 3. **Model:** sonnet.

## Acceptance criteria

- [x] `codeless ctl user.send_pane tool=zellij pane=terminal_3`, then
      `user.send_zellij text=hi` against the stub `zellij`: one call,
      `action paste --pane-id terminal_3 -- hi`. The same for tmux
      (`pane=%3`), kitty (`pane=id:7`) and wezterm (`pane=7`) with
      their calls as they are today.
- [x] `user.send_pane` with no parameters returns the pane of each
      tool that has one, and an empty list in a new session;
      `user.send_pane tool=tmux` returns that tool's, or null.
- [x] With no pane set, `user.send_zellij text=hi` and `user.send
      target=zellij` are 1004 `send.no_target`, the message names
      `user.send_pane`, and the stub saw no call.
- [x] `user.send_zellij text=hi pane=terminal_5` sends to
      `terminal_5` while `terminal_3` is set, and a send after it
      without `pane` goes to `terminal_3`. `user.send target=zellij
      pane=terminal_5` does the same.
- [x] `user.send_pane tool=zellij pane=-x`, `pane=""`, `pane=window`
      and a pane with a control character are 1001
      `send.invalid_pane`; a pane set before is unchanged. The same
      values as `pane` of a send are 1001 and start nothing.
- [x] Property test: for any tool and any pane `user.send_pane`
      accepts, the calls of a send carry that pane as exactly one
      argument directly after its flag, and for any string it
      refuses, nothing is stored.
- [x] A `[send.zellij]` table never gives the tool a pane, whatever
      keys it has. `[send.zellij] submit = true` alone loads with no
      issue, and a
      send then ends with the submit call. `config.reload` does not
      change a pane that was set.
- [x] `user.send` with no `target`: with one tool's pane set it uses
      that tool; with two set and no send yet it is 1004
      `send.no_target` and `data.targets` names both; after a send it
      uses the last one. `rpc.discover` lists the four tools as the
      values of `target` with no configuration at all.
- [x] Two sessions started from the same configuration, each with its
      own `user.send_pane`, send to their own panes.
- [x] The recipe in `docs/configuration.md`, read between its markers,
      loads with no issue and holds no pane; the documentation shows
      `user.send_pane` before the key, and says that no pane is an
      error.

## Execution notes

* **Crates:** codeless-ext (`send.rs`: the table loses the pane keys,
  the pane checks become a function on a string), codeless-core
  (`commands/send.rs`: the pane per tool in the `SendTargets` slot,
  `user.send_pane`, `pane?`, the fixed `target` schema;
  `commands/user.rs`: `SHIPPED`).
* **Commands:** adds `user.send_pane`; changes `user.send` and the
  four adapters.
* **Tests that change.** The tests of send-adapters, send-ui,
  send-adapters-kitty-wezterm and agent-recipe that name the pane in
  the configuration set it with `user.send_pane` instead
  (`crates/codeless-ext/tests/`, `crates/codeless-core/tests/`,
  `crates/codeless/tests/`, `mux_smoke.rs`); the brief names these
  edits, since they change existing tests. The lists of shipped
  commands in `crates/codeless/tests/run.rs`,
  `codeless-core/tests/commands.rs`, `discover.rs`, both
  `user_commands.rs` and `xtask/tests/docs.rs` gain the new name.
* **Docs:** `docs/configuration.md` ("Sending to a terminal",
  "Choosing the target and the template", "Sending to Claude Code");
  `cargo xtask docs` for the command reference.
* **Depends on:** agent-recipe merged (its section and test are
  rewritten here); the orchestrator's contract rows (notes, "The pane
  is chosen per viewer, 2026-12-08").
* **Model:** sonnet.

## As built (2026-12-08)

* `user.send_pane` keeps a pane per tool in the session's memory;
  `config.reload` leaves it. `pane?` on `user.send` and the four
  adapters is for one send. The `[send.<tool>]` tables hold `submit`
  (and kitty's `to`); a pane key in one is an unknown key like any
  other. `user.send`'s `target` enumerates the four tools.
* `pane` is taken as a string or a number: `codeless ctl ...
  pane=7` sends a JSON number.
* `user.send dry=true` needs a pane too: with none, 1004 as a real
  send. `user.send_pane pane=X` without `tool` is -32602
  (`send.pane_without_tool`); an unknown tool 1001
  `send.unknown_target`. A kitty table with a bad `to` leaves kitty
  unusable (1004 `send.no_target`), as before.
* Rewritten to the new way: the tests of send-adapters, send-ui,
  send-adapters-kitty-wezterm and agent-recipe that named the pane in
  the configuration (a `Scratch::pane` helper sets it over `ctl`); the
  ignored mux-smoke tests compile, not run; `docs/configuration.md`'s
  sending sections and the recipe.
* Verified by the orchestrator: ci, clippy (both feature sets), red 3
  of 3.
