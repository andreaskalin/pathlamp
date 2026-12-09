# An unknown setting suggests the one meant

As a reader whose settings file was written by hand or by an agent
I want an unknown setting reported with the nearest real one
so that a misspelling or a guessed name is fixed at once, not after a
search through the documentation.

## Refinement

* **Asked by Andreas, 2026-12-08.** codeless already reports an
  unknown option in a settings file as "no option `x`" with the file
  and line, skips it, and applies the rest
  (`crates/codeless-config/src/file.rs`, `apply_entry`). He has met
  misspelt settings, and settings an AI guessed that do not exist,
  several times. TOML has real comments, so there is no reason to
  stop reporting unknown keys: `# key = 42` pauses a setting and is
  not reported.
* **The hint:** when an unknown name is close to a known one, the
  report adds it: "no option `view.line_number`; did you mean
  `view.line_numbers`?". Close means a small edit distance (at most 2,
  or a third of the name's length, whichever is less), or the same
  last segment under another table (`line_numbers` given at the top
  level). At most one suggestion, the closest; none when two are
  equally close and different, or nothing is close.
* **Everywhere a name is checked:** options in the user and profile
  files and in `CODELESS` (`env.rs`), `config.set` and `config.get`
  (error 1001 `config.unknown_option` gains `data.did_you_mean`), and
  the fields of the tables loaded on their own (`[send.*]`,
  `[commands.*]`, `[open_with]`, key contexts under `[keys]`). Check
  first that each of those tables reports an unknown key at all; one
  that does not is made to, with the hint.
* The suggestion is computed from the names codeless knows, never from
  the file's text: nothing of the file is shown but the name itself,
  sanitised as reports already are.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [x] `view.line_number = true` in the user file is reported with its
      line as "no option `view.line_number`; did you mean
      `view.line_numbers`?", and the other settings of the file apply.
- [x] `config.set name=view.line_number value=true` is 1001
      `config.unknown_option` with `data.did_you_mean =
      "view.line_numbers"`; a name with nothing close has no
      `did_you_mean`.
- [x] An unknown key in `[send.zellij]`, `[commands.<name>]`,
      `[open_with]` and `[keys.<context>]` is reported with its line,
      with a hint when one is close.
- [x] `# view.line_number = true` is not reported.
- [x] Property test: for any known option name and any single edit of
      it (insert, delete, replace, swap of two neighbours) that is not
      itself a known name, the hint names the original, or no hint is
      given only when another known name is as close.

## Execution notes

* **Files:** `crates/codeless-config/src/file.rs`, `lib.rs`, `env.rs`,
  the loaders of the tables named above, `crates/codeless-core/src/commands/config.rs`
  (the error's data); `docs/configuration.md` (Inspecting); tests.
* **Contract:** `docs/command-signatures.md`, rows `config.set` and
  `config.get`: 1001 gains `data.did_you_mean`; the orchestrator edits
  it before dispatch.
* **Depends on:** nothing. Best after send-pane (ext 3), which removes
  `pane_id` from `[send.*]`, so its test of an unknown `[send.zellij]`
  key covers the case Andreas will meet.

## As built

* 2026-12-09, branch option-did-you-mean (sonnet). `did_you_mean(name,
  known)` in `crates/codeless-command/src/suggest.rs`: edit distance
  with a swap of neighbours as one edit, at most `min(2, len / 3)`,
  else the same last segment under another table; none on a tie. Used
  by `config.get`, `config.set`, `config.source`, `config.toggle`,
  `--set` and the settings files (1001 `config.unknown_option` with
  `data.did_you_mean`; the message "no option `x`; did you mean
  `y`?"), by `[commands.*]`, `[open_with.*]` and `[send.*]` (a key, and
  a misspelt tool), and by `[keys.X]` contexts, key names and
  modifiers. All four tables already reported unknown keys. The
  `CODELESS` flag letters get no hint (every short letter is one edit
  from the others).
* **Contract:** `codeless-keymap` now depends on `codeless-command` for
  the shared function (the crate table in `docs/architecture.md`,
  edited by the orchestrator: moving the function to `codeless-text`
  would have added more edges, not fewer).
* `cargo xtask ci` (a first run failed one ext test that passes alone
  and in a second full run: a build left stale by an interrupted
  `red` run in the same worktree), clippy without default features,
  `cargo xtask red` 4 of 4, by the orchestrator.
