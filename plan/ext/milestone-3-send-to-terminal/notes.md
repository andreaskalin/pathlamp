# Milestone 3 — Send to terminal: notes

Working notes of [the milestone](../milestone-3-send-to-terminal.md): adjustment
reports against the code, review findings and milestone-end results,
moved here on 2026-11-08 so that the milestone file stays an index.
Each story file carries its own adjustments.

## The pane is chosen per viewer, 2026-12-08

After the send demos Andreas asked why a pane id is in `config.toml`
at all, when it differs between sessions and layouts. Decided as P92
in `docs/decisions.md`; four stories follow from it. Each story file
carries its own background.

* **The reasoning.**
  * A pane id is a fact about one viewer and one agent pane while
    both live; the configuration file is shared by every viewer. In
    Andreas's setup (about four viewers, one zellij session per
    project, several Claude Code sessions per project folder) the
    pane changes between viewers always and between sends rarely.
  * A wrong pane does not fail. zellij numbers panes per session, so
    the same id is another program elsewhere, and with `submit =
    true` the text runs there. So no pane chosen is an error, as
    `codeless ctl` refuses to guess a session.
  * Finding the pane decides whether sending is used. Read from
    zellij 0.45.1 on his machine: `zellij action list-panes --json
    --all` reports each pane's id, title, command and directory, and
    `zellij --session NAME action list-panes` does it for another
    session. Claude Code's session name shows only in the pane's
    title (his tabs are all named by his layout). Two Claude Code
    panes can share a folder, so the agent cannot be found by command
    and directory alone: pairing is a pick, bound to the id.
  * A title can be set by anything printed in a pane, so it is a
    label only. zellij reports the command a pane was started with,
    not the foreground program; tmux reports the foreground program.
  * Rejected: an environment variable (fixed when the viewer starts),
    "the pane next to me" (his panes are stacked), finding the pane by
    its title.
  * The other direction, an agent asking the viewer
    (`codeless ctl --session NAME sel.get`), needs no pane and works
    across zellij sessions; a wrong viewer there is harmless, since
    nothing is pasted. It needs viewers with readable names, hence
    session-names. Andreas: only when asked, for now.
* **Andreas's answers (2026-12-08).** The pane leaves the file.
  `user.send_pane` as the name, tentatively. List the panes, then
  type the short id, to start with. Every live pane is a row, agents
  first. The list shows the viewer's own zellij session. A viewer's
  default name comes from the project folder. tmux is first-class
  and follows zellij directly.
* **Order:** send-pane (after agent-recipe has merged: it rewrites
  that recipe), session-names beside it (no shared files but
  `docs/configuration.md`, in other sections), then send-panes-zellij,
  then send-panes-tmux. Split roles: the two send-panes stories.
  Points: 18 → 34.
* **Contract rows the orchestrator writes before each dispatch.**
  * send-pane, `docs/command-signatures.md`: a new row
    `user.send_pane` (`tool?`, `pane?`; sets or reports the pane of a
    tool for this session; 1001 `send.invalid_pane`); the rows
    `user.send_zellij`, `user.send_tmux`, `user.send_kitty` and
    `user.send_wezterm` gain `pane?` and name the session's pane, not
    the `[send.<tool>]` table, as the target (`submit`, and kitty's
    `to`, stay in the table); the row `user.send` gains `pane?`, its
    `target` default becomes "the last used this session, else the
    only tool with a pane set", its schema enumerates the four tools,
    and 1004 `send.no_target` reads "no pane set". In
    `docs/command-api.md`, the list of shipped `user.*` commands
    gains `user.send_pane` (and the two adapters and `user.send` it
    does not name yet).
  * send-panes-zellij, `docs/command-signatures.md`: a new row
    `user.send_panes` (`tool?`; a job, then the `results` document
    `results:user.send_panes` and `panes[]`; 1001
    `send.no_pane_list`; 1004 `send.panes_unreadable`); the row
    `user.send_pane` says that for zellij it is a job that checks the
    pane (1004 `send.pane_gone`, 1001 `send.own_pane`); the rows
    `user.send_zellij` and `user.send` gain the list call before the
    paste and the errors 1004 `send.pane_gone` and
    `send.pane_changed`. `docs/command-api.md`: `user.send_panes` in
    the shipped list.
  * send-panes-tmux: the same three rows say tmux as well, and
    `user.send_tmux` gains the list call and the two errors.
  * session-names, `docs/command-api.md`, Discovery: "Session name"
    becomes "`--session NAME`, else a name made from the project
    folder (`NAME`, `NAME-2`, …), else the process id"; the `session`
    row of the catalogue gains `rename`. `docs/command-signatures.md`:
    a new row `session.rename` (`name`; `name`, `socket`; 1001 for a
    name that is not a plain file name, 1003 `session.name_taken`,
    1004 without a socket); `session.info` gains `root`;
    `session.list` gains `root?` and `current?` per session, asked of
    each with a wait of half a second. P6 and D5 (the socket is open
    by default, its directory and modes) are not touched.
* **Open, for Andreas.**
  * Where a viewer shows its own name: **the terminal title**
    (Andreas, 2026-12-08: "where it is most natural"; zellij's pane
    frame and i3's window title show it), with `session.info` always
    there. Story session-title. No code detects the old pane keys in
    a configuration file: codeless is not released, there are none
    (Andreas, 2026-12-08).
  * session-names came to 5 points with renaming (3 as first sized),
    and send-panes-tmux to 3 (2).
* **Ideas for later, not stories.**
  * A paired viewer keeps the title seen when it was paired ("paired
    with ✳ PR review") and shows it in its status line and in
    `session.list`, so the reader sees which agent it sends to after
    the title has changed.
  * Enter on a row of the pane list pairs (needs the list picker of
    `plan/backlog.md`); other zellij sessions (`session=`); a recipe
    script that prints the reader's file, cursor and selection for an
    agent; one command for that; a bridge that offers the commands to
    agents as MCP tools over standard input and output.

## Re-checked 2026-11-15 (against the code, before the first dispatch)

* **Decided by Andreas on 2026-11-15: every question of this re-check as
  recommended (P86 in `docs/decisions.md`).**

Each story carries a section of this date, with corrected criteria.
Andreas's decisions of 2026-10-31 (P82 in `docs/decisions.md`) stand:
the adapters are built in, the command prompt is the chooser, a
recipe is configuration. Where this section and the one of
2026-10-28 below differ, this one holds; so do the story files over
the design notes in the milestone file, which still speak of shipped
scripts and of `write-chars`.

* **What moved under the milestone since 2026-10-28.**
  * ext 1 and ext 2 merged. The entry point the adapters were to
    run with, `run_composed` in
    `crates/codeless-core/src/commands/user.rs`, was built for the
    editor: one program, its input a `codeless_ext::Stdin`
    (selection, document or none), no timeout. An adapter needs
    bytes it was given, a timeout and two or three programs in
    order, so send-adapters adds `run_calls` beside it.
    `Jobs::after` does not chain programs.
  * ext 2 made the shipped `user.*` commands a list (`SHIPPED`)
    that a declaration can replace; the five new commands join it.
  * The registry (`crates/codeless-command/src/registry.rs`) takes
    every command's parameter schema from a Rust type. The chooser
    of 2026-10-31 (question 2) needs a schema that enumerates what
    the configuration names, so send-ui adds one registry function
    that replaces a registered command's schema.
  * Today's release 2 fix made `codeless_term::sgr::printable_run`
    the one step that prepares a run for codeless's own terminal.
    It is not the step for a send (it is private to `codeless-term`
    and replaces line feeds too). The step for a send is
    `codeless_text::sanitise`, the one `doc.text` and `sel.get`
    already use, applied once more where the text leaves: a new
    type `Body` in `codeless-ext`.
  * The selection and the column cursor merged: a selection is
    `sel.start`'s or `sel.set`'s, `sel.get` returns the source range
    sanitised, and the tests set one with `sel.set` over `codeless
    ctl`. Nothing in the stories depended on the old shape.
  * Markdown 5 and the private state files are not involved: a send
    keeps nothing on disk, and the last used target and template
    live in a slot of the session.
  * Found by reading the tools on this machine, changed by nobody:
    zellij 0.45.1 has `zellij action paste`; `kitten @ send-text`
    (kitty 0.32.2) does not mark a paste unless `--bracketed-paste`
    is given, and without a socket talks to its controlling
    terminal; tmux is 3.7c here, while `cargo xtask mux-smoke` pins
    3.5a; `mux_smoke.rs` already runs a private zellij as well as a
    private tmux; wezterm is not installed.
* **Security: what the stories said, and what is added.** The
  stories of 2026-10-28 said that the body is never split, goes on
  the tool's input or as one argument after `--`, and that the
  target comes from configuration only. That holds, and there is no
  configuration layer from the project being read
  (`config_files.rs`: base, profiles, the user file). What they did
  not say:
  * *Control characters.* They sent the body "byte for byte". From
    `user.send` that is a sanitised selection, where an ESC is
    already `^[`. But `user.send_<tool> text=` takes any string over
    the socket, and a template's text and a file's name are put
    into the body after `sel.get`. Now every body is made by
    `Body::new`, which leaves tab and line feed as the only control
    characters; an ESC, and so the end marker of a bracketed paste,
    cannot be in one. Property-tested (send-adapters, criteria 1
    and 2; send-ui, criterion 7).
  * *The kitty call had no paste mode at all* and would have typed
    each line break as an Enter. Corrected to `--bracketed-paste
    enable` (send-adapters-kitty-wezterm).
  * *A line break is an Enter where there is no paste mode.* Not
    solvable from here; question 6.
  * *Placeholders in the selection.* A selection that holds `{path}`
    must stay as it is: one pass (prompt-templates, criterion 4).
  * *Invisible text.* Question 7.
  * *The target as an option.* A target that starts with `-` is a
    configuration issue (send-adapters, criterion 9).
  * *kitty's request on codeless's own terminal.* Question 5.
  * *The size.* A body over 65536 bytes is refused for every tool
    (an argument's limit on Linux is 131072 bytes, and zellij takes
    the text as an argument).
  * *What the reader is told.* The documentation says what a send
    is before it shows the recipe (agent-recipe).
  Not this milestone's, found on the way: `codeless_text::sanitise`
  passes the Unicode tag characters (U+E0000 to U+E007F), which
  carry text a person does not see and a language model reads.
  Whether the viewer shows them was not checked here; it is a
  question for release 2 if it does not.
* **Points: 18 (13 before 2026-11-15).** send-adapters 6 (5),
  send-adapters-kitty-wezterm 3 (new), prompt-templates 3, send-ui
  4 (3), agent-recipe 2.
* **The split.** send-adapters came to 9 with the runner, the body,
  four tools and two tests on real multiplexers. It is now the base
  with zellij and tmux, the two that are tested against the real
  tool here (6), and
  [kitty and wezterm](send-adapters-kitty-wezterm.md) (3), which
  wait for nothing the demo needs. No story is over 8.
* **Dispatch order**, at most two at a time:
  1. **send-adapters, the tests** (opus) beside **prompt-templates**
     (sonnet). File sets: the tests and stubs of
     `crates/codeless-ext/src/send.rs`,
     `crates/codeless-core/src/commands/send.rs` and
     `commands/user.rs` (`run_calls`), tests under
     `crates/codeless-ext/tests/`, `crates/codeless-core/tests/` and
     `crates/codeless/tests/` (`mux_smoke.rs` among them); and
     `crates/codeless-ext/src/templates.rs` (new), tests under
     `crates/codeless-ext/tests/`, `docs/configuration.md`. Shared:
     one line each in `crates/codeless-ext/src/lib.rs`.
  2. **send-adapters, the implementation** (sonnet), after the
     orchestrator has seen its tests red. File set:
     `crates/codeless-ext/src/send.rs`, `src/lib.rs`, `Cargo.toml`,
     `crates/codeless-config/src/file.rs`,
     `crates/codeless-core/src/commands/send.rs`, `commands/mod.rs`,
     `commands/user.rs`, `commands/config.rs`,
     `docs/configuration.md`, `docs/research/external-scripting.md`.
     prompt-templates may still be running beside it; the section
     "Sending to a terminal" is opened by whichever merges first.
  3. **send-ui** (sonnet), after both have merged. File set:
     `commands/send.rs`, `commands/user.rs`,
     `crates/codeless-command/src/registry.rs`, tests,
     `docs/configuration.md`. Alone: it shares `commands/send.rs`
     and `SHIPPED` with the story after it.
  4. **send-adapters-kitty-wezterm** (sonnet) beside
     **agent-recipe** (sonnet), after send-ui has merged. File
     sets: `crates/codeless-ext/src/send.rs`, `commands/send.rs`,
     `commands/user.rs`, tests, the kitty and wezterm paragraphs of
     "Sending to a terminal"; and the section "Sending to Claude
     Code" of `docs/configuration.md`,
     `docs/research/external-scripting.md`, one test under
     `crates/codeless/tests/`. Shared: `docs/configuration.md`, in
     different sections.
  The demo needs 1 to 3 and agent-recipe; kitty and wezterm are not
  on its path.
* **Split roles:** send-adapters only (its section says why and
  which tests the first agent writes). The others add no way for
  text to leave except through `Body`, and none edits `runtime.rs`
  or `session.rs`; the orchestrator reviews each diff for a second
  way out.
* **Tests and this machine.** Everything in `cargo xtask ci` runs
  against stubs. The two tests on real multiplexers are ignored and
  run by `cargo xtask mux-smoke --any-version` (tmux here is 3.7c,
  the pin 3.5a); each uses a private server, so no session Andreas
  is sitting in is touched.
* **Contract rows the orchestrator writes.**
  * Before send-adapters is dispatched:
    * `docs/architecture.md`, the crate table: the row of
      `codeless-ext` becomes "User commands as external programs,
      hooks, the editor table, the open-with rules, and the calls
      and templates of a send", depending on `command, text`.
    * `docs/command-api.md`, Names: the shipped `user.*` commands
      gain `user.send_zellij` and `user.send_tmux`.
    * `docs/command-signatures.md`, layer 2, one row for each of
      `user.send_zellij` and `user.send_tmux`: parameter `text`.
      Result a job handle; the job's result is a user command's
      (`exit`, `stdout`, `stderr`, `truncated`), that of the first
      of the tool's calls that exited nonzero, else of the last.
      The text is made safe first: every control character but tab
      and line feed is replaced as `doc.text` replaces it, CR LF
      becomes a line feed, and the characters U+E0000 to U+E007F
      become U+FFFD. It is sent as a bracketed paste to the target
      of `[send.zellij]` (`pane_id`) or `[send.tmux]` (`pane`), by
      `zellij action paste`, or by `tmux load-buffer` and
      `paste-buffer -p`; with `submit = true` in the table an Enter
      follows as a call of its own. Ten seconds for the whole send.
      1002 `send.empty`; 1003 `send.too_long` (over 65536 bytes);
      1004 `send.no_target`; 1004 `user.program_missing`; 1005
      `user.timeout`. A declaration of the same name replaces it.
      Source: ext 3, send-adapters.
  * Before send-ui, in `docs/command-api.md` (Names gain
    `user.send`) and `docs/command-signatures.md`, layer 2:
    * A row `user.send`: parameters `target?` (a configured tool;
      left out: the last used in the session, else the only one
      configured), `template?` (left out: the last used, else
      `refactor`), `dry?`. Result a job handle with `target`,
      `template`, `lines`, `bytes` and `warnings[]` (placeholders
      the template names and codeless does not know); with
      `dry=true` no job, and `text`, the body as it would be sent,
      and nothing is remembered. It renders the template with the
      selection (`sel.get`), the document's path relative to the
      project root, the selection's first line and the document's
      language, and sends the result with `user.send_<target>`,
      whose errors pass through. 1002 `sel.none`, 1006 without a
      client; 1001 `send.unknown_target`, `send.unknown_template`;
      1004 `send.no_target` when several are configured and none
      was used, `data.targets` naming them. The schema enumerates
      the configured targets and templates. A declaration named
      `send` replaces it. Source: ext 3, send-ui.
  * Before send-adapters-kitty-wezterm, the same two files: Names
    gain `user.send_kitty` and `user.send_wezterm`, and a row for
    each as for the two above, with `[send.kitty]` (`match`, `to?`)
    by `kitten @ send-text --bracketed-paste enable --stdin`, and
    `[send.wezterm]` (`pane_id`) by `wezterm cli send-text`; kitty
    also 1004 `send.kitty_no_socket` with neither `to` nor
    `KITTY_LISTEN_ON`. Source: ext 3, send-adapters-kitty-wezterm.
  * No row for prompt-templates or agent-recipe. The `[send]` table
    and the section "Sending to a terminal" are
    `docs/configuration.md` matter, written by the stories.
  * Not a contract file, but the orchestrator's to know before
    send-ui: `Registry::set_params_schema`, a new public function
    of `codeless-command`.
* **New questions for Andreas** (recommended defaults in brackets;
  numbered on from the three of 2026-10-28):
  (4) *zellij's own paste.* On 2026-10-28 the zellij adapter was to
  write the two markers of a bracketed paste itself, as bytes,
  around `zellij action write-chars`, because that was the only
  call known. zellij 0.45.1 has `zellij action paste`, which does
  the whole thing. Proposal: use it, one call instead of three, and
  codeless writes no escape sequence into another pane; a zellij
  too old to have it fails with zellij's own message in the job's
  result, and the documentation names the call [use `action
  paste`]. Blocks send-adapters.
  (5) *kitty only over a socket.* Without an address, `kitten @`
  talks to the terminal it runs in: it would write its request onto
  the screen codeless is drawing and wait for kitty's answer on the
  keyboard input codeless is reading. Proposal: the kitty adapter
  needs `to = "unix:…"` in `[send.kitty]` or `KITTY_LISTEN_ON` in
  the environment, and refuses otherwise (1004
  `send.kitty_no_socket`); the documentation shows `listen_on` in
  `kitty.conf`. The cost: no sending to kitty across ssh, where
  there is no socket to reach; inside zellij or tmux that route
  does not work anyway [socket only]. Blocks
  send-adapters-kitty-wezterm.
  (6) *A target that does not take a paste.* A bracketed paste is
  plain text to a program that has turned the mode on: Claude
  Code's prompt, a current bash, zsh or fish. In a program that
  has not (an old shell, `sh`, some REPLs) each line break is an
  Enter, so each line of the selection is run there, and the text
  may come from a file the reader does not trust. codeless cannot
  see the target's mode: tmux marks the paste only if the program
  asked, kitty can be told to mark it always, and what zellij and
  wezterm do is in their hands. Proposal: send, marked always where
  the tool lets codeless say so (kitty `--bracketed-paste enable`),
  with no option to turn it off; the documentation warns in plain
  words, before the recipe, that the target must be a program that
  takes a paste; send-adapters' test on real tmux and zellij also
  shows a pane without the mode, and the documentation says what
  was seen there. Not proposed: refusing a selection of more than
  one line, which would make the feature useless for code [send,
  and say so]. Blocks send-adapters and
  send-adapters-kitty-wezterm.
  (7) *What is sent is not always what is seen.* Three things. In a
  rendered markdown document the selection is the source, and holds
  what the rendering hides: an HTML comment, a link's target. The
  Unicode tag characters (U+E0000 to U+E007F) are invisible on most
  terminals, and a language model reads them as letters: a known
  way to hide an instruction to an agent in a file. And an agent
  that gets a long paste may show a placeholder for it, so looking
  at the agent's prompt before pressing Enter shows nothing.
  Proposal: (a) the tag characters become U+FFFD in every body
  (three flag emoji, England, Scotland and Wales, lose their
  shape in a send); (b) `user.send dry=true` returns the exact
  text and sends nothing, and every result says how many lines and
  bytes went; (c) the documentation says that the source is sent;
  (d) a preview of the body inside the viewer is not built now, and
  is judged at the demo [all four]. Blocks send-adapters (a) and
  send-ui (b).
  The limit of 65536 bytes, the unique name of the tmux buffer and
  `Registry::set_params_schema` are design, listed above for the
  orchestrator, and no questions.
* **⚠️ Human dependencies (checks, not questions).**
  * *Claude Code's bracketed paste and the trailing Enter*
    (Andreas, on his zellij and Claude Code). Blocks the merge of
    agent-recipe, not its dispatch, and nothing else. What to look
    at is listed in agent-recipe's section of this date: a paste of
    three lines arrives as one input and is not submitted; a
    separate Enter submits it; an Enter that follows the paste
    within milliseconds (`submit = true`) is neither lost nor taken
    into the paste; what a long paste looks like in the prompt. If
    the quick Enter is lost, that is a bug story for send-adapters.
  * *kitty remote control* (Andreas, on a kitty he sits at). Blocks
    the merge of send-adapters-kitty-wezterm, not its dispatch. To
    look at: with `allow_remote_control socket-only` and
    `listen_on unix:/tmp/kitty` in `kitty.conf`, that
    `KITTY_LISTEN_ON` is set in a window's shell; that `printf
    'one\ntwo' | kitten @ send-text --match id:N --bracketed-paste
    enable --stdin` puts two lines into the other window's prompt
    without running them; and what `--match` does with a title that
    two windows share. In his usual setup codeless runs on a remote
    host, where the local kitty's socket is not reachable: the
    kitty adapter is for codeless run locally.
  * *zellij `action paste` on the host he uses* (Andreas: `zellij
    --version` and `zellij action paste --help` there). The suite
    shows what the call does on 0.45.1. Blocks the demo only: an
    older zellij there is upgraded, or question 4 is answered
    otherwise before send-adapters is dispatched. This replaces the
    check of 2026-10-28 (the markers through `zellij action
    write`), which the suite now does.
  * *wezterm* (nobody has one at hand). The adapter is written from
    wezterm's documentation and tested against a stub. Blocks
    nothing; the documentation says it is untried until someone
    has tried it.

## Adjusted (2026-10-28, against the code)

Each story carries its own section. What applies to the milestone:

* **Where the milestone stands.** tui 5 is done: `sel.get` is a view
  command in `crates/codeless-tui/src/selection.rs` and returns
  `range` and `text` (sanitised, as `doc.text` of the range), 1002
  `sel.none` without a selection and 1006 without a client; ext 1's
  context-passing reaches it by `Context::dispatch("sel.get", {})`,
  and this milestone takes the text the same way. `codeless-ext` and
  the `user.*` runner are ext 1's and not merged yet. The milestone
  starts after ext 1 and after ext 2's open-in-editor, whose
  composed-declaration entry point in `commands/user.rs` (argv, mode,
  stdin) is what the adapters run with; `spawn::run` (user-commands)
  takes the child's stdin as bytes, so the body goes on the tool's
  stdin and never into a command line.
* **The design notes, corrected.**
  * "Adapters, each a shipped script": nothing installs scripts.
    codeless is one binary; `scripts/` holds developer tooling
    (`install-smoke.sh`); the release milestones package the binary;
    and ext 1's `run` finds a program on `$PATH` or by a path (P69,
    2). A script in the repository reaches no reader. The adapters
    are built in: Rust commands in `codeless-core` that compose the
    tool's own command line (question 1); the tool (`kitten`,
    `zellij`, `tmux`, `wezterm`) is the only external program. No
    shipped configuration layer is needed either (P69, 3): the
    default templates are built into `codeless-ext`.
  * "The body is sent as a bracketed paste": each tool differently,
    and the adapter knows which. `kitten @ send-text` has
    `--bracketed-paste` (research section 2); `tmux paste-buffer -p`
    pastes bracketed; `wezterm cli send-text` pastes unless
    `--no-paste`; `zellij action write-chars` writes characters as if
    typed, with no paste mode at all, so the zellij adapter sends the
    markers itself (`ESC [ 2 0 0 ~` before and `ESC [ 2 0 1 ~` after,
    as bytes through `zellij action write`, the body through
    `write-chars`), to be checked on a real zellij (⚠️ 3 below).
    Submitting is a second call per tool: `send-text` with `\r` and
    the paste off, `zellij action write 13`, `tmux send-keys -t PANE
    Enter`, `wezterm cli send-text --no-paste` with `\r`.
  * "The zellij adapter first": holds, with one more reason. With no
    `--pane-id`, `write-chars` writes to the focused pane, which is
    codeless's own pane when codeless runs inside zellij. A target is
    therefore required for every tool and never defaulted (1004).
  * "The tmux flags are partly unverified": the manual the research
    cites lists `load-buffer [-b name] path` with `-` for standard
    input and `paste-buffer [-dpr] [-b name] [-t target-pane]`, `-p`
    for a bracketed paste and `-d` deleting the buffer after. The
    story confirms them against a real tmux as planned, in the
    ignored multiplexer tests (`crates/codeless/tests/mux_smoke.rs`:
    a private tmux server on a socket in the test's directory, run
    by `cargo xtask mux-smoke`, not by `ci`; tmux and zellij are on
    this machine, wezterm is not).
  * The picker (send-ui): there is none to build from. `prompt.open`'s
    kinds are `command`, `search`, `find`, `filter`, `project`,
    `files` and `headings` (`crates/codeless-tui/src/prompt.rs`; the
    two finders are a candidate list under the line,
    `prompt/finder.rs`), and `hints.show` labels the links on the
    screen (`hints.rs`). Question 2 makes the command prompt the
    chooser.
* **Waves.** Wave 1, two parallel worktrees: send-adapters
  (`crates/codeless-ext/src/send.rs`, `crates/codeless-core/src/commands/send.rs`,
  config `file.rs` for the reserved table `send`) and
  prompt-templates (`crates/codeless-ext/src/templates.rs`, pure,
  with the shipped defaults). Both parse a part of the `[send]`
  table, `send.rs` the targets and `templates.rs`
  `[send.templates.*]`; the `lib.rs` one-liners and the
  reserved-table line are expected overlaps. Wave 2: send-ui
  (`commands/send.rs` again: `user.send` and the `Send` slot). Wave
  3: agent-recipe (documentation and the ⚠️ checks).
* **Split roles:** none by the guide's triggers. Security: the body
  is the selection's text, document content, handed to a program
  that types it into another terminal. It goes on the tool's stdin,
  or as one argument after `--` where the tool takes text on its
  command line (`write-chars`), never split, never into codeless's
  own terminal; the target (`match`, `pane_id`, `pane`) comes from
  configuration only, never from a document. The orchestrator
  reviews send-adapters' diff with ext 1's security notes in hand.
* **⚠️ Human dependencies.** (1) How Claude Code treats a bracketed
  paste, and whether a trailing Enter submits it, is unverified
  (research section 2): Andreas runs agent-recipe's recipe on his
  own zellij and Claude Code and the finding goes into
  `docs/research/external-scripting.md`. (2) kitty remote control
  needs `allow_remote_control` or `remote_control_password` in
  `kitty.conf`, and `--listen-on` from outside the kitty window; the
  documentation says so. (3) New: whether zellij passes the
  bracketed-paste markers sent as bytes through `zellij action
  write` to the pane unchanged is checked by Andreas on his zellij
  before send-adapters is called done; the suite proves only what
  the stub receives.
* **Contracts.** The four adapters and `user.send` are `user.*`
  commands codeless ships (ext 2, question 1). The `[send]` table and
  the templates are `docs/configuration.md` matter. Nothing else is
  touched.
* **Decided by Andreas on 2026-10-31: every open question below as
  recommended (the default in brackets), P82 in `docs/decisions.md`.**
  The ⚠️ human dependencies (checks on real tools) are not questions
  and stay open.
* **Open questions for Andreas** (recommended defaults in brackets):
  (1) *Adapters built in, not scripts.* The plan ships four scripts
  under `scripts/send/` declared as user commands (story
  send-adapters). Nothing installs scripts: codeless is one binary,
  and ext 1's `run` finds programs on `$PATH` or by path. Proposal:
  the adapters are Rust commands in `codeless-core`
  (`user.send_kitty`, `user.send_zellij`, `user.send_tmux`,
  `user.send_wezterm`, each taking `text`), composing the tool's
  command line and running it through ext 1's runner with the body
  on stdin; no scripts, no shipped configuration layer; the track
  README's "shipped scripts" stance narrows to what the
  documentation shows as recipes [yes]. Blocks send-adapters.
  (2) *The chooser.* No list picker exists (story send-ui). Proposal:
  `user.send target= template=`, both optional (the last used in the
  session, else the one configured target and the template
  `refactor`), and the command prompt as the chooser: the command's
  parameter schema enumerates the configured targets and template
  names, so `:user.send template=` completes them (`prompt.complete`
  completes enumerated values today); a key binds `user.send` with
  the reader's choice. A list picker (`prompt.open kind=choose`) is a
  tui story later if wanted, noted in the backlog [yes]. Blocks
  send-ui.
  (3) *The recipe's command.* The story registers `user.send_claude`
  (story agent-recipe). With (1) and (2) a recipe is configuration,
  a target and a template, and the command is `user.send
  target=zellij template=refactor`, bound to a key; no command of
  its own [yes]. Blocks agent-recipe.
* **Points:** 13, unchanged: send-adapters 5, prompt-templates 3,
  send-ui 3, agent-recipe 2. Models: sonnet for all four.

## Demo, 2026-12-26

Andreas ran the demo on 0.2.0, from his laptop: the pane list, pairing and a send with the `refactor` template to a real Claude Code in zellij, which then did the refactoring. It works, but the pairing is too much to type and to learn (release 5, send-picks-the-pane), and its messages are wrong or missing (send-says-what-happened). The refusals were tried by Claude only.
