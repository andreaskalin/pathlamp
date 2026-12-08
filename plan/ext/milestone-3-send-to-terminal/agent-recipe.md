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

## Adjusted (2026-11-15, against the code)

Where this section and the one of 2026-10-28 differ, this one holds.

* **Stale.**
  * "Does zellij pass the markers": the zellij adapter sends no
    markers of its own any more; it calls `zellij action paste`
    (send-adapters, milestone question 4), and what that puts into
    a pane is shown by send-adapters' ignored test on a real
    zellij. What is left for a person is Claude Code's side, and
    the zellij on the host Andreas uses.
  * The order in the documentation: zellij and tmux first (they are
    tested against the real tools here), then kitty with its
    prerequisites and its socket, then wezterm, said to be untried
    on a real one. The kitty and wezterm part is written by
    whichever of this story and send-adapters-kitty-wezterm merges
    second.
  * Tests that load what the documentation shows exist
    (`crates/codeless/tests/user_guide.rs`,
    `scripting_guide.rs`); the recipe's test is written as they are.
* **New: the documentation says what a send is.** A reader who
  copies the recipe sends text from files they may not trust into a
  program that acts on text. The section "Sending to Claude Code"
  says, in plain words and before the recipe:
  * what is sent is the file's text, and an agent may follow
    instructions written in it;
  * the selection is the source: in a rendered markdown document it
    holds what the rendering hides, and `user.send dry=true` shows
    exactly what would be sent;
  * `submit = true` sends without a look; it is off in the recipe;
  * the target must be a program that takes a bracketed paste (the
    agent's prompt, a current bash, zsh or fish). In one that does
    not, each line of the selection is run as it arrives.
* **⚠️ What Andreas checks** (blocks this story's merge, not its
  dispatch), on his zellij and Claude Code, with a selection of
  three lines:
  * with `submit = false` the text arrives in the prompt as one
    input with its line breaks, and nothing is submitted;
  * `zellij action write --pane-id … 13` after it submits it;
  * with `submit = true`, where the Enter follows the paste within
    milliseconds, the Enter submits and is neither lost nor taken
    into the paste;
  * what Claude Code shows for a long paste (the text, or a
    placeholder).
  The findings replace the `[unverified]` marker in
  `docs/research/external-scripting.md`, section 2, and the recipe's
  text says what was found. If the quick Enter is lost, that is a
  bug story for send-adapters (a pause before the submit), not a
  change made here.
* **Files touched:** `docs/configuration.md` (the section "Sending
  to Claude Code": what a send is, the recipe between markers, how
  to find the pane, the key, what submit does),
  `docs/research/external-scripting.md` (the marker replaced by the
  finding), a test under `crates/codeless/tests/`.
* **Split roles:** none (documentation and a test).
* **Points:** 2 (unchanged).
* **Model:** sonnet.

## Acceptance criteria

- [x] The recipe's configuration, read from `docs/configuration.md`
      between its markers, loads with no configuration issue, and
      `rpc.discover` then lists `user.send` with `zellij` among its
      `target` values.
- [x] `codeless ctl user.send target=zellij template=refactor` against
      the stub `zellij` delivers the rendered `refactor` text as one
      body, what prompt-templates renders for the selection.
- [x] With the recipe's `submit = false`, the stub sees no `write …
      13` after the body; with `submit = true` set in the recipe, it
      does.
- [x] Changing `pane_id` in the configuration alone changes the
      `--pane-id` the stub observes.
- [x] The key binding the documentation shows, loaded from between
      its markers, binds `user.send target=zellij template=refactor`
      to an unmodified key in the `normal` context.
- [x] The documentation says the four things under "what a send is"
      above, names kitty's prerequisites (`allow_remote_control` or
      `remote_control_password`, `listen_on` or `--listen-on`) and
      how a pane is found for each of the four tools; the research
      file's section 2 no longer says `[unverified]` about Claude
      Code's paste handling (⚠️ Andreas).

## Execution notes

* **Crates:** none (documentation and a test).
* **Commands:** none new.
* **Depends on:** send-adapters, prompt-templates, send-ui (merged).
  ⚠️ Andreas's check blocks the merge.
* **Model:** sonnet.

## As built (2026-12-08)

* Andreas's check (2026-12-08, zellij 0.45.1, Claude Code 2.1.339): the
  paste arrived in Claude Code as one input with its line breaks and
  was not submitted with `submit = false`; `zellij action write 13`
  submitted it; with `submit = true` Claude Code started at once.
  Claude Code showed the paste once as `[Pasted text #1 +6 lines]`,
  once in full. Written into the recipe (no more "keep `submit` off")
  and into the research file's section 2.
* The recipe still names the pane in `[send.zellij] pane_id`: P92
  (2026-12-08) takes the pane out of the configuration file, and story
  send-pane rewrites the recipe and this story's test to it.
* Verified by the orchestrator: ci, clippy (both feature sets), red 1
  of 1.
