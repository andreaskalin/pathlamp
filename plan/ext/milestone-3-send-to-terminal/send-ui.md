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

## Acceptance criteria

- [ ] Under `serve --headless` with a selection set (`sel.set`),
      `codeless ctl user.send target=zellij template=refactor`
      against a stub `zellij` ends with the stub receiving as the
      body exactly what prompt-templates renders for `sel.get`'s
      text and the document's facts; the result carries the job
      handle, `target` and `template`.
- [ ] With `[send.kitty]` and `[send.zellij]` both configured,
      `target=kitty` invokes the stub `kitten` and not `zellij`.
- [ ] Without a selection the command is 1002 `sel.none` and no stub
      is called; without a client, 1006.
- [ ] With one target configured, `user.send template=explain` uses
      it without `target`; with two configured and none used yet,
      `user.send` is 1004 `send.no_target` naming both in
      `data.targets`.
- [ ] After a `target=kitty template=fix` send, `user.send` with no
      parameters reuses both in the same session; a template with an
      unknown placeholder renders, and the result lists it in
      `warnings`.
- [ ] `rpc.discover`'s schema for `user.send` enumerates the
      configured targets and the template names, so `prompt.complete`
      on `user.send template=` offers them; after `config.reload`
      with a new template the enumeration has it.

## Execution notes

* **Crates:** codeless-core.
* **Commands:** adds user.send.
* **Depends on:** send-adapters, prompt-templates.
* **Model:** sonnet.
