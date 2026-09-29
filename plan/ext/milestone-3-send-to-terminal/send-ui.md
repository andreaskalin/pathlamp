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

## Acceptance criteria

- [ ] `codeless ctl user.send` with a stubbed adapter and a selection
      present ends with the stub adapter receiving the rendered
      template text on stdin.
- [ ] With two configured targets, the picker lists both; choosing the
      second one invokes that adapter, not the first.
- [ ] Aborting the target picker (`Esc`) sends nothing to any adapter
      (the stub receives zero calls).
- [ ] With one configured target, no target picker is shown and the
      template picker opens directly.
- [ ] Repeating the send with no explicit choice reuses the previous
      send's target and template within the same session.

## Execution notes

* **Crates:** codeless-ext.
* **Commands:** adds user.send.
* **Depends on:** send-adapters, prompt-templates.
* **Model:** sonnet.
