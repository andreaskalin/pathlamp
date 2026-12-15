# The panes of my zellij session, and a check before each send

As a reader about to pair a viewer with an agent
I want a list of the panes I could send to, with what runs in each
so that I pick the agent by what I recognise and not by a number I
had to look up, and so that a send is refused when that pane is no
longer what I picked.

## Refinement

* **Background.** send-pane lets the reader set the pane with
  `user.send_pane`, but the id still has to be found. Andreas runs
  several Claude Code sessions in one project folder (an orchestrator,
  a reviewer, an implementer), so "the agent in this folder" is not
  one pane: pairing is always a pick (his answers of 2026-12-08, P92).
  What zellij can show for a pick was read from zellij 0.45.1 on his
  machine: `zellij action list-panes --json --all` gives, per pane,
  `id`, `is_plugin`, `exited`, `title`, `pane_command`, `pane_cwd`,
  `tab_name` and more.
* **What each field is trusted for.**
  * The **id** is what a pick binds to. It is the only field used to
    address a pane.
  * The **command** and the **directory** are zellij's own facts
    about the pane's program. They are shown, used for sorting, and
    the command is what the check compares.
  * The **title** is the most readable field (Claude Code puts its
    session's name there) and the least trustworthy: anything printed
    in a pane can set it. It is a label: shown, made safe, cut to 60
    characters, and never matched on, sorted by or compared. A Claude
    Code session's name is not a property anything outside can ask
    for (Andreas, 2026-12-08: it lives in the agent's own context);
    the terminal title is the only place it shows. The label is the
    title as it was when the list was made, and it may have changed
    since.
* **`user.send_panes tool?`** is a job. It runs the tool's list call
  and opens the `results` document `results:user.send_panes`, as
  `git.status` opens its own: one line per pane with the id, the
  command, the directory (relative to the home directory where it is
  under it) and the title; a first line says how to pair
  (`user.send_pane tool=zellij pane=ID`). The lines link nowhere. The
  job's result is the document's info and `panes[]` (`id`, `command`,
  `directory`, `title`, `tab`, `paired`). `tool` defaults to the
  multiplexer the viewer runs in (`ZELLIJ` set: zellij); with none or
  several it is 1001 and names the tools that can list. This story
  builds zellij; kitty and wezterm are 1001 `send.no_pane_list`.
* **Which panes are rows** (Andreas, 2026-12-08: every pane, agents
  first): every terminal pane of the viewer's own zellij session that
  has not exited. Plugin panes and the viewer's own pane
  (`ZELLIJ_PANE_ID`) are left out. Order: panes whose command's
  program name is a known agent (`claude`, `codex`, `gemini`, `aider`,
  `opencode`) first, then panes whose directory is under the viewer's
  project root, then by id. The pane now paired is marked.
* **Pairing checks the pane.** For zellij, `user.send_pane tool=zellij
  pane=ID` becomes a job: it lists, and pairs only when that id is a
  terminal pane that has not exited and is not the viewer's own. It
  records the pane's command. A pane that is not there is 1004
  `send.pane_gone`; the viewer's own is 1001 `send.own_pane`; nothing
  is set then. The job's result is `tool`, `pane`, `command`,
  `directory`.
* **The check before each send.** A send to zellij lists first, in
  the same job and within the send's ten seconds. The pane must be
  there, alive and not the viewer's own (1004 `send.pane_gone`), and
  for the paired pane its command must be the one recorded (1004
  `send.pane_changed`, with both commands in `data`). Nothing is
  pasted otherwise. A send with its own `pane` gets the first check
  only. A list call that fails, or output that cannot be read, ends
  the send: a send is never made unchecked.
* **What the check does not catch**, said in the documentation: zellij
  reports the command a pane was started with, not what runs in the
  foreground (seen 2026-12-08: a pane reported `claude` while Claude
  Code ran a shell command). An agent started by hand in a shell pane
  is a `/bin/bash` pane before and after the agent quits. The check
  catches a closed pane, an exited one, and an id that means another
  program after the session was started again.
* **The output is untrusted text.** Titles, commands and directories
  come from programs and file names. Every string from the list goes
  through `pathlamp_text::sanitise` before it is in a result or a
  document, the title is cut after that, and an id that is not
  `terminal_N` drops its row. Output over 1 MiB, or not the JSON
  expected, is 1004 `send.panes_unreadable`. A field zellij does not
  give is empty; only `id` is needed.
* **Out of scope:** another zellij session than the viewer's own
  (`zellij --session NAME action …` lists one; pasting into a pane
  the reader cannot see waits until it is missed); Enter on a row to
  pair (a list picker, `plan/backlog.md`); tmux (send-panes-tmux).
* **Split roles: yes.** The story puts another program's output on
  the screen and decides from it whether text is pasted: sanitising
  in the guide's sense. The first agent writes the failing tests and
  stubs; the orchestrator checks them red (`cargo xtask red`, and
  `cargo xtask mux-smoke --any-version` for the ignored one); the
  second implements without editing them.
* **Points:** 5. **Model:** opus for the tests, sonnet for the
  implementation.

## Acceptance criteria

- [x] Property test: for any list of panes whose `title`, `command`,
      `directory` and `tab` are any strings, the document's text and
      the result's strings hold no control character but the line
      feeds between rows, no bidi control and no character of U+E0000
      to U+E007F; the document has the first line and exactly one
      line per pane, each starting with that pane's id; and no title
      is longer than 60 characters.
- [x] Property test: the parser, given any JSON value, returns panes
      or an error and never panics; every pane it returns has an id
      of the shape `terminal_N`; an entry with `is_plugin` or
      `exited` true, or with the viewer's own id, is never returned.
- [x] Against a stub `zellij` that prints a recorded `list-panes
      --json --all` of five panes (two `claude`, a shell, a plugin,
      the viewer's own): `pathlamp ctl user.send_panes` runs exactly
      `action list-panes --json --all`, the job's `panes` are the two
      `claude` panes and then the shell, and `doc.text
      path=results:user.send_panes` shows them in that order under
      the first line.
- [x] A title of `"\u{1b}]0;x\u{7}claude"` is shown with the escape
      as visible characters, and a pane whose title is `claude` but
      whose command is `/bin/bash` sorts as a shell, not as an agent.
- [x] `user.send_pane tool=zellij pane=terminal_2` against the stub
      pairs, and its result holds the command and directory the list
      gave. `pane=terminal_9` (not listed) is 1004 `send.pane_gone`,
      the viewer's own id is 1001 `send.own_pane`, and neither
      changes the pane set before. After pairing, `user.send_panes`
      marks that row `paired`.
- [x] A send after pairing makes two calls: the list, then the paste.
      When the stub's list no longer has the pane, or has it as
      exited, the send's job fails with 1004 `send.pane_gone`; when
      the pane's command differs, with 1004 `send.pane_changed` and
      both commands in `data`. The stub saw no `paste` and no `write`
      in either case.
- [x] A send with `pane=terminal_4` is refused when `terminal_4` is
      not listed, and sent when it is, whatever its command.
- [x] A stub that exits 1 on `list-panes`, one that prints text that
      is not JSON, and one that prints more than 1 MiB each end
      `user.send_panes`, the pairing and a send with an error (the
      tool's exit, or 1004 `send.panes_unreadable`), and no paste is
      made. A stub that sleeps is ended by the send's timeout.
- [x] `user.send_panes` with neither `ZELLIJ` nor `tool` is 1001 and
      names the tools; `tool=kitty` is 1001 `send.no_pane_list`.
- [x] Ignored test (`cargo xtask mux-smoke`), against a private
      zellij with two panes: `user.send_panes` lists the other pane
      and not the viewer's stand-in; pairing with it and sending
      shows the text in that pane; after that pane is closed the
      send fails with `send.pane_gone`.
- [x] The documentation shows the list, says that the title is a
      label a program can set, and says what the check does not
      catch.

## Execution notes

* **Crates:** pathlamp-ext (`panes.rs`, new and pure: the `Pane`
  type, the zellij parser, the order, the rows of the document, the
  check as a function from a list and a pairing to a verdict),
  pathlamp-core (`commands/send.rs`: `user.send_panes`, the recorded
  command in the `SendTargets` slot, the job form of `user.send_pane`;
  `commands/user.rs`: a step of `run_calls` whose captured output is
  given to a check that lets the later calls start or ends the send).
  The `results` document is made as `commands/git_status.rs` makes
  its own.
* **Commands:** adds `user.send_panes`; `user.send_pane` and the
  zellij sends gain the list call.
* **Docs:** `docs/configuration.md` ("Sending to a terminal",
  "Sending to Claude Code": the list replaces `zellij action
  list-panes` in a shell); `docs/research/external-scripting.md`,
  section 2 (what `list-panes` reports); `cargo xtask docs`.
* **Depends on:** send-pane; the orchestrator's contract rows (notes,
  "The pane is chosen per viewer, 2026-12-08").
* **Model:** opus for the tests, sonnet for the implementation.

## As built (2026-12-15)

* `pathlamp-ext/src/panes.rs`: `parse_zellij` (1 MiB limit, `terminal_N`
  from the numeric id or a digit string, strings through `sanitise` and
  then any remaining control character, which sanitising lets through
  (tab, line feed), made U+FFFD; title cut to 60 characters after that),
  `order`, `rows`, `find`, `check`, and `list_call`. A directory under
  the home directory is shown as `~/...`; the paired row is marked
  ` (paired)` after the id.
* `commands/user.rs`: `run_calls_inspecting`: the first call's stdout
  (limit 1 MiB + 1) goes to an `Inspect` once it has exited 0; it
  continues the later calls, or ends the job with a result or an error.
  A list that exits nonzero ends the job with that call's `exit`,
  `stdout`, `stderr` (as any failed call of a send does); it is a result,
  not an error.
* `commands/send.rs`: `user.send_panes` (job; the document and the
  result's info are made by a follow-up on the main thread, as
  `git.status`'s are), the zellij form of `user.send_pane` (a job; the
  viewer's own pane is refused at once, 1001 `send.own_pane`; the pane
  and its command are set by the follow-up, the pane normalised to
  `terminal_N`), and the list step before each zellij send (the recorded
  command is checked only for the paired pane). `ZELLIJ` and
  `ZELLIJ_PANE_ID` are read through `SendEnv`.
* Docs: `docs/configuration.md` (the list, the label, what the check does
  not catch), `docs/research/external-scripting.md` section 2, and the
  generated command reference.
* Ignored smoke test run against zellij 0.45.1: passes.
