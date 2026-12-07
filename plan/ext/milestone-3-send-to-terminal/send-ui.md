# Choosing target and template

As a reader
I want to pick which terminal and which instruction template to use
before I send
so that one send key covers every adapter and every template, instead
of a key per combination.

## Refinement

* Adds `user.send`, the command a later key binding uses: reads the
  current selection (`sel.get`), then opens a picker built from the
  existing `hints.show`/`prompt.open` commands listing the configured
  targets and templates, and on acceptance renders the chosen template
  and invokes the matching adapter command from `send-adapters` (for
  example `user.send_kitty`) with the rendered text as its stdin,
  reusing the same external-process runner the adapters already use.
* Two picks, target then template, each a small `prompt.open` flow;
  `Esc` at either step aborts and sends nothing.
* The last-used target and template are remembered for the session
  (not persisted to disk), so a repeated send needs only the send key
  and Enter.
* With exactly one adapter configured, the target step is skipped and
  the template picker opens directly.
* Out of scope: editing the rendered text before sending; noted as
  future work if ever wanted.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * There is no picker to build from: `prompt.open` has the kinds
    `command`, `search`, `find`, `filter`, `project`, `files` and
    `headings` (`crates/codeless-tui/src/prompt.rs`), and
    `hints.show` labels links (`hints.rs`). What exists for choosing
    is the command prompt with completion: `prompt.complete`
    (`crates/codeless-core/src/commands/prompt.rs`) completes a
    parameter's value from the enumerated values of its schema. So
    the command is `user.send target= template=`, its schema
    enumerating the configured targets and template names, and the
    command prompt is the chooser (question 2 of the milestone). The
    schema is built when the command is registered, after the
    configuration is loaded, and again on `config.reload`, as ext 1
    re-registers the user commands and refreshes the discovery slot.
  * The selection: `sel.get` by `Context::dispatch`, 1002 `sel.none`
    and 1006 passed through as they are (a send needs a selection,
    unlike a user command's empty stdin).
  * Rendering: prompt-templates' `render` with the facts of the
    current document; delivery: `Context::dispatch("user.send_<tool>",
    {text})` (send-adapters), the job handle returned with `target`,
    `template` and `warnings` (the unknown placeholders).
  * The defaults: `target` given, else the last used in this session,
    else the only configured target, else 1004 `send.no_target` with
    the configured names in `data.targets`; `template` given, else
    the last used, else `refactor`. The last used pair lives in a
    `Send` slot of the registry (`Registry::insert_state`, as every
    slot), never on disk.
* **What the story got wrong or left open.**
  * "A picker built from `hints.show`/`prompt.open`" and the two
    `Esc` steps: no such thing exists, and a core command cannot
    drive a view prompt. The command takes parameters; the key the
    reader binds carries the choice or leaves it to the defaults; a
    list picker is a later tui story if wanted (backlog).
  * "Reusing the same external-process runner the adapters use": it
    dispatches the adapter command, so there is one runner.
  * The title stays; the story is the command and its defaults.
* **Files touched:** `crates/codeless-core/src/commands/send.rs`
  (`user.send`, the `Send` slot, the schema from the configuration),
  tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (the `user.send`
  paragraph of "Sending to a terminal": the defaults, completion, a
  key binding example).
* **Split roles:** none.
* **Points:** 3 (unchanged).
* **Model:** sonnet.

## Adjusted (2026-11-15, against the code)

Where this section and the one of 2026-10-28 differ, this one holds.

* **Stale.**
  * "The schema is built when the command is registered": the
    registry cannot do that. Every `register*` function of
    `crates/codeless-command/src/registry.rs` takes the schema from
    the parameter type (`P: JsonSchema`), and a Rust type cannot
    enumerate what a configuration file names. `prompt.complete`
    still completes a parameter's value from the `enum` of its
    schema (`commands/prompt.rs::enumerated`), and takes the schema
    from the registry. So the registry gains one function that
    replaces a registered command's parameter schema
    (`Registry::set_params_schema(name, schema) -> bool`), and
    `commands/send.rs` calls it after registering and after every
    `config.reload`, before `refresh_discovery`. The type still
    reads `target` and `template` as strings and the handler checks
    them, so a schema that is out of date can never let a value
    through. This is public API of `codeless-command` and no
    contract file names it; the orchestrator knows of it before the
    dispatch.
  * `user.send` joins `SHIPPED` (`commands/user.rs`), so a
    declaration `[commands.send]` replaces it.
  * The delivery: `Context::dispatch("user.send_<tool>", {text})`
    holds. The command names the tools from `codeless-ext`'s list of
    them (`Tool`), so the kitty and wezterm story adds no line here.
  * The selection: `sel.get` is 1002 `sel.none`, 1002
    `sel.no_document` or 1006, each passed on as it is. Since the
    column cursor merged, a selection is `sel.start`'s or `sel.set`'s;
    the tests use `sel.set` over `codeless ctl` against `serve
    --headless`, as `crates/codeless/tests/user_commands.rs` does.
  * The values for the template: `{line}` is `sel.get`'s
    `range.start.line`; the path, the language and the root as
    `commands/user_context.rs` reads them (`Open::current()`,
    `default_root`). For a document that is not a file (standard
    input, the help, a list) `{path}` is empty, as `CODELESS_FILE`
    is unset for it.
* **New: what the reader is told** (milestone question 7). The
  selection is the source, not the screen: in a rendered markdown
  document it holds what the rendering hides (an HTML comment, a
  link's target). And an agent that gets a long paste shows a
  placeholder for it, so "review before sending" in the agent's
  prompt may show nothing. So:
  * the result carries `lines` and `bytes` of the body beside
    `target`, `template` and `warnings`, and the viewer's message
    for the finished job is the usual one for a user command;
  * `user.send dry=true` renders, makes the body and returns it as
    `text` with the same fields, starts nothing and remembers
    nothing. It needs a target as a real send does, so that it says
    what a send would do.
  A preview in the viewer is not built here.
* **An unknown name.** `target` or `template` that is not among the
  configured ones is 1001 (`send.unknown_target`,
  `send.unknown_template`), its `data` listing the names there are;
  nothing is sent.
* **No key is bound** in any shipped profile; the reader binds
  `user.send` (agent-recipe shows how).
* **Files touched:** `crates/codeless-core/src/commands/send.rs`
  (`user.send`, the `Send` slot, the schema from the configuration),
  `commands/user.rs` (`SHIPPED`),
  `crates/codeless-command/src/registry.rs` (the one function, and
  its test), tests under `crates/codeless-core/tests/` and
  `crates/codeless/tests/`, `docs/configuration.md` (the `user.send`
  paragraph of "Sending to a terminal": the defaults, completion,
  `dry`, a key binding example).
* **Split roles:** none. The text goes through the adapter's `Body`
  and nowhere else (a criterion); `runtime.rs` and `session.rs` are
  not edited.
* **Points 3 → 4**: the registry function, `dry` and the unknown
  names.
* **Model:** sonnet.

## Acceptance criteria

- [x] Under `serve --headless` with a selection set (`sel.set`),
      `codeless ctl user.send target=zellij template=refactor`
      against a stub `zellij` ends with the stub receiving as the
      body exactly what prompt-templates renders for `sel.get`'s
      text and the document's values; the result carries the job
      handle, `target`, `template`, `lines` and `bytes`.
- [x] With `[send.tmux]` and `[send.zellij]` both configured,
      `target=tmux` invokes the stub `tmux` and not `zellij`.
- [x] Without a selection the command is 1002 `sel.none` and no stub
      is called; without a client, 1006.
- [x] With one target configured, `user.send template=explain` uses
      it without `target`; with two configured and none used yet,
      `user.send` is 1004 `send.no_target` naming both in
      `data.targets`. `target=nowhere` is 1001 `send.unknown_target`
      and `template=nothing` is 1001 `send.unknown_template`, each
      listing the names there are, and no stub is called.
- [x] After a `target=tmux template=fix` send, `user.send` with no
      parameters reuses both in the same session; a template with an
      unknown placeholder renders, and the result lists it in
      `warnings`.
- [x] `user.send dry=true target=zellij` returns `text`, equal to
      what the stub receives for the same send without `dry`, calls
      no stub, returns no job and does not change what the next
      `user.send` without parameters uses.
- [x] The text is made safe by the adapter and only there: with a
      template whose text holds an ESC (`"\u001b"` in the user
      file), the stub receives `^[` in its place, and `dry=true`
      returns the same.
- [x] `rpc.discover`'s schema for `user.send` enumerates the
      configured targets and the template names, so `prompt.complete`
      on `user.send template=` offers them; after `config.reload`
      with a new template the enumeration has it.
- [x] A declaration `[commands.send]` replaces the shipped command.

## Execution notes

* **Crates:** codeless-core, codeless-command (one registry
  function).
* **Commands:** adds user.send.
* **Depends on:** send-adapters, prompt-templates (both merged);
  milestone question 7; the orchestrator's contract row.
* **Model:** sonnet.

**From prompt-templates (orchestrator, 2026-11-15):** the documentation
of templates was held back until a command uses them; this story
writes it, from the text at the end of `prompt-templates.md`.

## As built (2026-12-07)

* `codeless-ext`'s `Tool::ALL` and `Tool::named` are public, so core
  names the tools from that list; send-adapters-kitty-wezterm extends
  `ALL`.
* `Registry::set_params_schema` (`codeless-command`) replaces a
  command's parameter schema; `commands/user.rs`'s `is_declared` keeps
  it from overwriting a declared `user.send`'s.
* Target and template are resolved before `sel.get`, so 1001 and 1004
  come before a selection error. `dry` runs the empty and too-long
  checks too. `lines` and `bytes` count the made-safe body.
* 1006 (no client) and `sel.no_document` are tested in core with a
  stand-in `sel.get`: `serve --headless` always has a size.
* `docs/configuration.md` gained "Instruction templates" (held back by
  prompt-templates) and "Choosing the target and the template".
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 2 of 2; after merging tags-provider's `main`, core and xtask
  tests and the docs check again.
