# Every bound command has a short label

As a casual user
I want each key described in two or three words
so that a key sheet can tell me what a key does at a glance.

## Refinement

* Design decided with Andreas (2026-10-10) after two independent
  passes (the orchestrator's and Fable's): the glance is a key sheet,
  the first screen of the help document (`key-sheet`). This story is
  its data.
* **Labels are data keyed by command string, shared by all
  profiles**: `crates/codeless-keymap/profiles/labels.toml` maps a
  command string as the profiles write it to a group and a label,
  `"view.scroll unit=half_page count=-1" = ["move", "half page up"]`,
  and holds the ordered list of groups: move, search, links and
  history, panes, select, view, session. The command strings are the
  same in vi, emacs and less, so one table serves all three. A
  description from `rpc.discover` cannot do it: `view.scroll` has one
  description and needs six labels.
* `keys.effective` reports `label` and `group` for a binding whose
  command string is in the table. **Contract change**
  (`docs/command-signatures.md`), made by the orchestrator before
  dispatch; Andreas has agreed.
* **The lint keeps it from rotting**: `keys.lint` fails when a
  command string bound in a shipped profile has no label, or the
  table holds a command string no shipped profile binds, or a group
  not in the list.
* A user's binding of a command string in the table gets its label
  and group; any other user binding has none (the sheet falls back
  to the command's summary).

## Acceptance criteria

- [ ] `codeless run keys.effective` gives `label` and `group` for
      every binding of the vi, emacs and less profiles and the base
      layer.
- [ ] `keys.lint` reports a bound command string without a label, a
      label whose command string is bound nowhere, and an unknown
      group; it is clean on the shipped profiles.
- [ ] A `keys.bind` of a command string in the table reports the
      table's label; one of a string not in it reports none.
- [ ] Labels are at most 20 characters (a test over the table).

## Execution notes

* **Crates:** codeless-keymap (table, loader, lint), codeless-core
  (`keys.effective`).
* **Commands:** keys.effective (result gains `label`, `group`),
  keys.lint (new rule).
* **Depends on:** keys/milestone-3.
* **Model:** sonnet.
