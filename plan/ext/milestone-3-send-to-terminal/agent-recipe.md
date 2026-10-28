# Recipe for Claude Code

As a reader
I want a ready-to-use recipe for sending to Claude Code
so that starting to use the send feature means copying a working
config, not designing one from scratch.

## Refinement

* Ships a documented recipe: a `[send.templates.refactor]`-style
  config plus a target pointed at a pane whose title or command line
  matches Claude Code, using whichever adapter fits the reader's setup
  (kitty or zellij, per the milestone's design notes).
* The body is delivered as a bracketed paste; submitting (the `\r`) is
  a separate, explicit step, left off by default, because how Claude
  Code treats pasted input is unverified in the research.
* This story is where that fact gets verified: Andreas runs the recipe
  against his own kitty/zellij/Claude Code setup, and the finding —
  whether a bracketed paste needs a trailing Enter to be submitted — is
  written back into `docs/research/external-scripting.md`, replacing
  the `[unverified]` marker.
* kitty remote control is a prerequisite the documentation states
  plainly: `allow_remote_control` or `remote_control_password` in
  `kitty.conf`, and `--listen-on` when codeless runs outside the kitty
  window it targets.
* Out of scope: templates or adapters beyond what the earlier stories
  in this milestone already built; this story only assembles and
  verifies the recipe.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * With the milestone's questions 1 to 3 as recommended, a recipe is
    configuration and a key: `[send.zellij] pane_id = "…"` with
    `submit = false`, the shipped `refactor` template, and a
    `[keys.normal]` binding of `user.send target=zellij
    template=refactor` (the `[keys.<context>]` tables,
    `crates/codeless-core/src/commands/keys.rs::apply_user_file`).
    The command is send-ui's; nothing is registered here.
  * Finding the pane, per tool, goes into the documentation: zellij
    exports `ZELLIJ_PANE_ID` in each pane; tmux `tmux display -p
    '#{pane_id}'`; kitty `kitten @ ls` lists windows with their
    titles for `--match`; wezterm exports `WEZTERM_PANE`. Each is
    confirmed from the tool's documentation while writing.
  * The test reads the recipe from the documentation: tests that read
    `docs/*.md` exist (`crates/codeless/tests/run.rs`), so the TOML
    between two marker comments in `docs/configuration.md` is what
    the test loads (`config_files::load` with it as the user file)
    and runs against the stub `zellij`, as send-adapters' tests do.
  * ⚠️ The verification: Andreas runs the recipe on his zellij and
    Claude Code, with `submit` off and on, and the finding (does a
    bracketed paste need a trailing Enter; does zellij pass the
    markers) replaces the `[unverified]` markers in
    `docs/research/external-scripting.md`, section 2. The story is
    done when the documentation says what was found.
* **What the story got wrong or left open.**
  * "Registers exactly the one command `user.send_claude`": no
    command of its own (question 3); the recipe documents `user.send`
    with a target and a template.
  * "Not hardcoded in the script": there is no script; the target is
    the configuration's.
  * "Whichever adapter fits (kitty or zellij)": the documentation
    shows zellij first, then kitty with its prerequisites, then tmux
    and wezterm in a line each.
* **Files touched:** `docs/configuration.md` (a section "Sending to
  Claude Code": the recipe between markers, how to find the pane,
  the key, what submit does), `docs/research/external-scripting.md`
  (the markers replaced by the finding), a test under
  `crates/codeless/tests/`.
* **Split roles:** none.
* **Points:** 2 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [ ] The recipe's configuration, read from `docs/configuration.md`
      between its markers, loads with no configuration issue, and
      `rpc.discover` then lists `user.send` with `zellij` among its
      `target` values.
- [ ] `codeless ctl user.send target=zellij template=refactor` against
      the stub `zellij` delivers the rendered `refactor` text as one
      body, byte for byte what prompt-templates renders for the
      selection.
- [ ] With the recipe's `submit = false`, the stub sees no `write 13`
      after the body; with `submit = true` set in the recipe, it does.
- [ ] Changing `pane_id` in the configuration alone changes the
      `--pane-id` the stub observes.
- [ ] The documentation names kitty's prerequisites
      (`allow_remote_control` or `remote_control_password`,
      `--listen-on`) and how a pane is found for each of the four
      tools; the research file's section 2 no longer says
      `[unverified]` about Claude Code's paste handling (⚠️ Andreas).

## Execution notes

* **Crates:** none (documentation and a test).
* **Commands:** none new.
* **Depends on:** send-adapters, prompt-templates, send-ui.
* **Model:** sonnet.
