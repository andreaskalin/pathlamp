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

## Acceptance criteria

- [ ] The shipped recipe configuration parses without error and
      registers exactly the one command it documents (for example
      `user.send_claude`).
- [ ] `codeless ctl` invoking that command against a stubbed adapter
      delivers the rendered "Refactor" template as one bracketed-paste
      body, matching send-ui's rendering byte for byte.
- [ ] With the recipe's default `submit = false`, the stub receives no
      trailing `\r`; with `submit = true` set in the recipe, it does.
- [ ] The recipe's target match pattern is read from its own config
      section, not hardcoded in the script: changing it in
      configuration alone changes the match value the stub observes.

## Execution notes

* **Crates:** codeless-ext (recipe configuration and documentation
  only; no new library code beyond what send-adapters and send-ui
  already built).
* **Commands:** none new.
* **Depends on:** send-adapters, prompt-templates, send-ui.
* **Model:** sonnet.
