# Adapters for terminals

As a reader
I want a shipped adapter for my terminal multiplexer or terminal
so that codeless can hand text to the terminal running my coding agent
without codeless reimplementing a terminal, ssh client or multiplexer.

## Refinement

* Four scripts under `scripts/send/`, shipped in the default config as
  ordinary user commands using only the `run`/`mode`/`stdin`/`stdout`/
  `timeout` contract: `user.send_kitty`, `user.send_zellij`,
  `user.send_tmux`, `user.send_wezterm`. `mode = "async"`, `stdin =
  "selection"`, `stdout = "ignore"`; `timeout` still applies as a safety
  kill for a hung adapter, the same as any async command.
* Each script reads the body to send from stdin and looks up its own
  target from its own config section (for example `[send.kitty] match
  = "title:^claude"`), then calls the target's own remote-control tool:
  kitty → `kitten @ send-text --match <match> --stdin`; zellij →
  `zellij action write-chars --pane-id <id>` with the body; tmux →
  `tmux load-buffer -b codeless -` then `tmux paste-buffer -p -d -b
  codeless -t <pane>`; wezterm → `wezterm cli send-text --pane-id <id>`.
* Submitting (a trailing Enter in the target pane) is a separate,
  optional step controlled by a `submit` flag per adapter, off by
  default, so the reader can review before sending. When on, the
  adapter sends the bracketed-paste body, then sends a literal `\r` as
  a second call.
* The zellij adapter is implemented and tested first, per the
  milestone's design note: the owner runs codeless on a remote host
  inside zellij, with the agent in another zellij pane.
* The tmux flags (`-p`/`-d` on `paste-buffer`, `-` for stdin on
  `load-buffer`) are marked partly unverified in the research; this
  story verifies them against a real tmux instance and updates
  `docs/research/external-scripting.md`.
* Out of scope: instruction templates and the target/template picker
  (the next two stories). This story only proves each adapter delivers
  a literal string to a literal target.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.**
  * The run: the composed-declaration entry point of ext 1's
    `commands/user.rs` (added by ext 2's open-in-editor): argv, `mode
    = async`, stdin the body's bytes (`spawn::run`'s stdin variant,
    written on a thread of its own), stdout and stderr captured, a
    timeout of 10 s as the safety kill. The result is the job's
    `{exit, stdout, stderr}`; a tool that exited nonzero shows as ext
    1's status-line message (`user.send_zellij: exit 1: <stderr>`).
    Each adapter is a Rust command `user.send_<tool> text=` (question
    1 of the milestone), the body a string parameter as `clip.copy
    text=` takes one.
  * The configuration: a reserved table `send` in
    `codeless_config::file` (ext 1's `commands`, ext 2's `open_with`;
    `crates/codeless-config/src/file.rs`), parsed by
    `crates/codeless-ext/src/send.rs` (new, pure): `[send.kitty]
    match`, `[send.zellij] pane_id`, `[send.tmux] pane`,
    `[send.wezterm] pane_id`, each with `submit = false`;
    `[send.templates.*]` is prompt-templates' and is skipped here.
    Read from every layer's text (`ConfigLoad::files`), the later
    replacing per tool, replaced on `config.reload`.
  * The calls, pure functions in `send.rs` from a target and a body
    to one or two `Call { argv, stdin }`: kitty `kitten @ send-text
    --match MATCH --stdin`, the body on stdin; zellij `zellij action
    write --pane-id ID 27 91 50 48 48 126`, then `write-chars
    --pane-id ID -- BODY`, then `write --pane-id ID 27 91 50 48 49
    126` (the markers of a bracketed paste, which `write-chars`
    does not add); tmux `tmux load-buffer -b codeless -` with the
    body on stdin, then `tmux paste-buffer -p -d -b codeless -t
    PANE`; wezterm `wezterm cli send-text --pane-id ID`, the body on
    stdin. With `submit = true` a last call: kitty `send-text --match
    MATCH --bracketed-paste disable --stdin` with `\r`; zellij `write
    --pane-id ID 13`; tmux `send-keys -t PANE Enter`; wezterm
    `send-text --no-paste --pane-id ID` with `\r` as its text. The
    exact spellings of the kitty and wezterm flags are confirmed from
    `kitten @ send-text --help` and `wezterm cli send-text --help`
    while building, and the zellij markers on a real zellij (⚠️ 3 of
    the milestone).
  * Tests: stubs named `kitten`, `zellij`, `tmux` and `wezterm` in a
    temp directory first on `PATH`, each appending its arguments and
    its stdin to a file (as `crates/codeless/tests/external_policy.rs`
    does for the URL program), run through `serve --headless` and
    `codeless ctl user.send_zellij text=… --wait`, or an in-process
    `Session` with `wait_job`. The real-tmux check is an ignored
    test beside `crates/codeless/tests/mux_smoke.rs`, run by `cargo
    xtask mux-smoke`: a private server (`-S`, `-f`), a pane that
    turns bracketed paste on and runs `cat -v` (`printf
    '\033[?2004h'; cat -v`), the adapter, then `capture-pane -p`
    shows the body between `^[[200~` and `^[[201~`. The orchestrator
    runs it before merging.
* **What the story got wrong or left open.**
  * "Four scripts under `scripts/send/`, shipped in the default
    config": built in (milestone, question 1). `stdin = "selection"`
    and `stdout = "ignore"` were the declaration's; the body is now
    the `text` parameter, and what the tool prints is the job's
    result.
  * Bracketed paste per tool and the `--` before a body on a command
    line were not said; both are above.
  * "An adapter with no configured target reports 1004": holds, and
    is the only behaviour with no target; zellij's "focused pane"
    default is never used.
  * The timeout: 10 s, fixed; a hung tool is killed as a timed-out
    user command is (1005 `user.timeout`).
* **Files touched:** `crates/codeless-ext/src/send.rs` (new),
  `lib.rs`, `crates/codeless-config/src/file.rs` (the reserved
  table), `crates/codeless-core/src/commands/send.rs` (new),
  `commands/mod.rs`, `commands/config.rs` (reload), tests under
  `crates/codeless-ext/`, `crates/codeless-core/tests/` and
  `crates/codeless/tests/` (the ignored tmux test among them),
  `docs/configuration.md` (a section "Sending to a terminal": the
  table, the four tools, how a pane is named per tool, what submit
  does, kitty's prerequisites), `docs/research/external-scripting.md`
  (the tmux marker, once confirmed).
* **Split roles:** none; the orchestrator reviews the diff for the
  security notes (the body never split, the target never from a
  document).
* **Points:** 5 (unchanged).
* **Model:** sonnet.

## Adjusted (2026-11-15, against the code)

Where this section and the one of 2026-10-28 differ, this one holds.
The story is now the base and the two multiplexers (zellij, tmux);
kitty and wezterm are
[their own story](send-adapters-kitty-wezterm.md), split off because
the whole came to 9 points.

* **Stale.**
  * "The composed-declaration entry point … stdin the body's bytes …
    a timeout of 10 s": ext 2 built `run_composed`
    (`crates/codeless-core/src/commands/user.rs`) for the editor. It
    takes `stdin: Option<codeless_ext::Stdin>` (selection, document
    or none, fetched by `user_context::prepare`), has no timeout and
    starts one program. Bytes are one level down
    (`codeless_platform::spawn::Input::Bytes`). An adapter needs
    bytes it was given, a timeout and two or three programs in
    order, so the story adds a third entry point beside
    `run_composed` and `run_rule`: `run_calls` (below).
    `Jobs::after` does not chain programs: its follow-up runs on the
    main thread and only shapes the job's result.
  * The zellij calls. zellij 0.45.1 (on this machine, and the
    version `cargo xtask mux-smoke` pins) has `zellij action paste
    [--pane-id ID] <CHARS>`, "paste text to the terminal (using
    bracketed paste mode)". One call replaces the three of
    2026-10-28 (the markers written as bytes around `write-chars`),
    and codeless then writes no escape sequence of its own into
    another pane (milestone question 4).
  * "The body … byte for byte": only for a body that is already
    clean. The body is made safe here, whoever gave it (below).
  * "⚠️ 3, checked by Andreas on his zellij": `mux_smoke.rs` already
    runs a private zellij (`ZELLIJ_SOCKET_DIR` in the scratch
    directory) beside the private tmux, so what `action paste` puts
    into a pane is an ignored test here, not a human check. What is
    left for Andreas is the version of zellij on the host he uses.
  * `-b codeless`: one buffer name for every send, so two sends at
    once would paste each other's text. The name is unique to the
    send.
  * tmux on this machine is 3.7c (a snap); `mux-smoke` pins 3.5a, so
    the orchestrator runs it with `--any-version` here. 3.7c lists
    `load-buffer [-b buffer-name] [-t target-client] path` and
    `paste-buffer [-dprS] [-s separator] [-b buffer-name] [-t
    target-pane]`. Without `-r`, `paste-buffer` turns each line feed
    into a carriage return, as a terminal's own paste does; the
    adapter leaves that as it is, and the real-tmux test asserts
    what arrives.
* **New since then.**
  * The shipped `user.*` commands are a list (`SHIPPED` in
    `commands/user.rs`) that a declaration of the same name
    replaces; `user.send_zellij` and `user.send_tmux` join it.
  * `declared_by` reads tables of declarations (`run`, `mode`, …).
    `[send.<tool>]` is not one, so `codeless-ext/src/send.rs` has
    its own parser and returns its issues with their lines, which
    core adds to `ConfigLoad::issues` as `commands/open_with.rs`
    does. `[send]` becomes a reserved table in
    `crates/codeless-config/src/file.rs` as `open_with` did.
  * Configuration has no layer from the project being read: base,
    profiles and the user file only (`config_files.rs`); `CODELESS`
    and `--set` set options, not tables. So a target can only come
    from the reader's own files. The story keeps it so.
  * Every test that starts codeless has one isolated environment
    (`crates/codeless/tests/common`, `Scratch`): `scratch.program`
    makes a stub on its `PATH`, `scratch.run_job` runs a command and
    waits for its job.
* **Security: the body is a paste into another program's input.**
  Split out here because it is the point of the story.
  * *What reaches an adapter.* From `user.send` the selection as
    `sel.get` returns it, which is `codeless_text::sanitise`d: ESC
    is already the two characters `^[`, a lone carriage return
    `^M`; tab, line feed and CR LF pass. But `user.send_<tool>
    text=` is a command of its own, callable over the socket with
    any string, and a template's text is configuration. So the
    adapter does not trust its input: one type, `Body`, in
    `codeless-ext/src/send.rs`, is the only thing a call can carry
    as the text, and the only way to make one is `Body::new(text)`:
    `codeless_text::sanitise` (the one sanitising function; it is
    idempotent, so a selection is unchanged), then CR LF to a line
    feed, then the Unicode tag characters U+E0000 to U+E007F to
    U+FFFD (milestone question 7). What is left of the control
    characters is tab and line feed. An ESC, and so the end marker
    of a bracketed paste (`ESC [ 2 0 1 ~`), cannot be in a body.
    `codeless-ext` gains the dependency on `codeless-text` for this
    (a row of the crate table, the orchestrator's).
  * *A line break is an Enter where there is no paste mode.* A
    bracketed paste is text only to a program that has turned the
    mode on. In one that has not, each line of the selection is run.
    tmux's `-p` marks the paste only when the pane's program asked
    for it, and codeless cannot ask a pane for its mode through
    these tools. The story does not solve this; the documentation
    says it plainly (milestone question 6).
  * *One argument, after `--`.* zellij takes the text on its command
    line. It is one argument after `--`, so a body that starts with
    `-` is text; no shell is involved (`spawn::run`). An argument
    has a limit (131072 bytes on Linux), so a body over 65536 bytes
    is refused for every tool, before anything starts, with one
    limit to explain.
  * *The target.* From the reader's configuration only. A value that
    starts with `-` would be read by the tool as an option: a
    configuration issue, and the tool has no target then. zellij's
    `pane_id` is `terminal_N`, `plugin_N` or `N`.
  * *Nothing left behind.* The tmux buffer holds the selection in
    the tmux server. `paste-buffer -d` deletes it; when the paste
    fails, `delete-buffer` is called for it.
* **The runner, `run_calls`** (`commands/user.rs`): given the calls
  of one send (each an argv and an input: a `Body`, the submit's
  carriage return, or nothing) and the job's command. The program
  is found on the main thread, so a tool that is not there is 1004
  `user.program_missing` at once; the environment is
  `user_context::prepare`'s (the context variables, over the
  inherited one, so `ZELLIJ_SESSION_NAME` and `TMUX` reach the
  tool); the first call starts on the main thread and the rest on
  the job's worker, each waited for in `start`'s slices, the loop
  shared with it. A call that exits nonzero ends the send: the
  job's result is that call's (`exit`, `stdout`, `stderr`,
  `truncated`), and the calls after it are not started, except a
  call marked as cleanup. Ten seconds for the whole send, then the
  running program is killed with its group: 1005 `user.timeout`;
  `job.cancel` does the same. Nothing here touches `runtime.rs` or
  `session.rs`.
* **Files touched:** `crates/codeless-ext/src/send.rs` (new: the
  table, `Body`, `Tool`, the calls), `src/lib.rs`, `Cargo.toml`
  (`codeless-text`); `crates/codeless-config/src/file.rs` (the
  reserved table); `crates/codeless-core/src/commands/send.rs`
  (new), `commands/mod.rs`, `commands/user.rs` (`run_calls`,
  `SHIPPED`), `commands/config.rs` (reload); tests under
  `crates/codeless-ext/tests/`, `crates/codeless-core/tests/`,
  `crates/codeless/tests/` (stubs through `Scratch`, and the two
  ignored tests in `mux_smoke.rs`); `docs/configuration.md` (opens
  "Sending to a terminal": the table, zellij and tmux, how a pane
  is named, what submit does, and the warning about a target
  without paste mode); `docs/research/external-scripting.md`
  (section 2: the tmux flags confirmed, zellij's `paste`).
* **Split roles: yes** (none before). The story decides which bytes
  of a file reach another program's input, which is sanitising in
  the guide's sense. The first agent writes the failing tests and
  the stubs the code needs to compile: the properties of `Body` and
  of the calls, the stub tests of the first nine criteria, and the
  two ignored tests. The orchestrator checks them red (`cargo xtask
  red`, and `cargo xtask mux-smoke --any-version` for the ignored
  two). The second agent implements without editing them.
* **Points 5 → 6**: zellij is one call now and kitty and wezterm
  left (-2); `run_calls`, `Body` with its properties, the limit, the
  target's shape, the cleanup and the real-zellij test came (+3).
* **Model:** opus for the tests, sonnet for the implementation
  (sonnet for both before).

## Acceptance criteria

- [x] Property test: for any string, `Body::new` gives a text with
      no control character but tab and line feed (no other C0, no
      DEL, no C1), none of the nine bidi embedding, override and
      isolate characters and no character of U+E0000 to U+E007F; so
      it never holds ESC or the end marker of a bracketed paste.
      Making a body of a body's text changes nothing. A text of
      letters, digits, spaces, tabs and line feeds is unchanged.
      `"a\u{1b}[201~\r\nb\rc"` becomes `a^[[201~`, a line feed,
      `b^Mc`.
- [x] Property test: for any body and any target that the table
      accepts, the calls of each tool carry the body exactly once
      and whole (one argument directly after `--`, or one call's
      input), the target as exactly one argument directly after its
      flag, and otherwise only the tool's fixed words.
- [x] With `[send.zellij] pane_id = "terminal_3"`, `codeless ctl
      user.send_zellij text="-hi there"` against a stub `zellij`
      makes one call, `action paste --pane-id terminal_3 -- -hi
      there` (the body one argument), with nothing on its input,
      and nothing more.
- [x] With `[send.tmux] pane = "%3"`, the stub `tmux` sees
      `load-buffer -b NAME -` with the body on its input, then
      `paste-buffer -p -d -b NAME -t %3`, `NAME` starting with
      `codeless-` and differing between two sends; when the stub
      fails the paste, it also sees `delete-buffer -b NAME`.
- [x] Ignored tests (`cargo xtask mux-smoke`), each against a
      private server and a pane that turns bracketed paste on and
      runs `cat -v`: after `user.send_tmux`, and after
      `user.send_zellij`, the pane shows the body's lines between
      `^[[200~` and `^[[201~`. A second pane that never turned the
      mode on shows what the tool does there, and the documentation
      says what was seen. This confirms the tmux flags the research
      marked unverified.
- [x] With `submit = false` (the default) no call follows the body;
      with `submit = true` one does: `zellij action write --pane-id
      ID 13`, `tmux send-keys -t PANE Enter`.
- [x] A tool with no `[send.<tool>]` table, or one without its
      target, is 1004 `send.no_target` and starts nothing. An empty
      `text` is 1002 `send.empty`. A body over 65536 bytes is 1003
      `send.too_long`, its `data` the size and the limit. A tool
      that is not on `PATH` is 1004 `user.program_missing`. Nothing
      is started in any of these.
- [x] A first call that exits 1 ends the send: the job's result has
      `exit` 1 and the stub's `stderr`, and the later calls did not
      run. A stub that sleeps is killed after the send's timeout
      and the job fails with 1005 `user.timeout`; `job.cancel` ends
      it too.
- [x] A target changed in the user file takes effect after
      `config.reload`. `submit = "later"`, a key the tool's table
      does not have, a `pane` or `pane_id` that starts with `-` and
      a zellij `pane_id` that is not `terminal_N`, `plugin_N` or `N`
      are each a configuration issue with the file and the line, and
      the last two leave the tool without a target.
      `[send.templates.*]` is skipped without an issue.
- [x] A declaration `[commands.send_zellij]` replaces the shipped
      command, and removing it and reloading brings the shipped one
      back.

## Execution notes

* **Crates:** codeless-ext (and its new dependency on
  codeless-text), codeless-config (the reserved table),
  codeless-core.
* **Commands:** adds user.send_zellij, user.send_tmux.
* **Depends on:** ext/milestone-1 and ext/milestone-2 (merged);
  milestone questions 4, 6 and 7; the orchestrator's contract rows
  (notes, "Re-checked 2026-11-15").
* **Model:** opus for the tests, sonnet for the implementation.

## As built (2026-12-07)

* Split roles: red step by the first agent (4 red commits); the
  implementer (sonnet) did not edit them. One test edit with
  Andreas's leave (2026-12-07): the reload test compared `job.list` to
  empty after two sends, but finished jobs stay listed (P19); it now
  compares the list before and after the refusal.
* `docs/releasing.md`: `codeless-ext` moved after `codeless-text` in
  the publish order (the new dependency).
* A cleanup call (tmux `delete-buffer`) runs only after a failed call
  that was not the first, as the tests require.
* `[send.kitty]` and `[send.wezterm]` are skipped without an issue for
  send-adapters-kitty-wezterm; another tool name is an issue. An empty
  pane or one with a control character is an issue too.
* Seen on real tools (`cargo xtask mux-smoke --any-version`, tmux 3.8,
  zellij 0.45.1): a pane that never turned bracketed paste on got no
  markers; tmux turned each line feed into a carriage return, zellij
  kept it. Written into `docs/configuration.md` and
  `docs/research/external-scripting.md`.
* Verified by the orchestrator: ci, clippy (both feature sets), deny,
  red 4 of 4, mux-smoke 4 of 4, stress 10 of 10.
