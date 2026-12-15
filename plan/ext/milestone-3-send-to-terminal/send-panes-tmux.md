# The panes of my tmux session

As a reader who runs pathlamp and an agent in tmux
I want the same list of panes and the same check before a send as a
zellij user has
so that pairing a viewer with an agent works the same in the
multiplexer most people use.

## Refinement

* **Background.** send-panes-zellij built the list
  (`user.send_panes`), the pairing that checks the pane and the check
  before each send, for zellij. Andreas does not use tmux, but
  pathlamp is for the public and many do, so tmux follows directly
  (Andreas, 2026-12-08). Everything that is not tmux's own is reused:
  the `Pane` type, the order, the document, the verdict of the check,
  the step of `run_calls`.
* **The list call** is `tmux list-panes -s -F FORMAT`: the panes of
  the viewer's own tmux session (`-s`), as the zellij list is of the
  viewer's own session. tmux 3.8 on the development machine answers
  `#{pane_id}`, `#{pane_current_command}`, `#{pane_current_path}` and
  `#{pane_title}`; `#{pane_dead}` and `#{window_name}` are from the
  manual and are confirmed by the ignored test.
* **A line format that text cannot forge.** tmux prints one line per
  pane, and a directory's name or a title is free text: with a fixed
  separator, text holding the separator and a line break could make
  up a row with another pane's id under an agent's name, and a pick
  would bind to it. So the fields are separated, and each record is
  ended, by a marker made new for each call (random, 16 hexadecimal
  digits between two fixed characters), given in `FORMAT`. Text in a
  pane cannot know it. Output is cut into records at the marker, not
  at line ends; a record with another number of fields than asked
  for, or an id that is not `%N`, makes the whole output unreadable
  (1004 `send.panes_unreadable`): a row is never guessed.
* **What is a row:** every pane that is not dead and is not the
  viewer's own (`TMUX_PANE`). The id is `%N`, and it is what pairing
  binds to: `user.send_pane tool=tmux pane=%3`. A `pane` of another
  form that tmux takes for `-t` (`work:1.2`) stays possible for a
  single send and for pairing; then the check resolves it first with
  `tmux display-message -p -t PANE '#{pane_id}'` and goes on with the
  id, so the paste goes to the pane that was checked.
* **The check** is the zellij one. tmux reports the program in the
  foreground (`pane_current_command`), so here the check also sees
  an agent that quit and left a shell. What it reports while an agent
  runs a child program is seen in the ignored test and written into
  the documentation; if it is the child, the documentation says that
  a send during a tool run is refused and why.
* **Defaults.** `user.send_panes` with no `tool` uses tmux when
  `TMUX` is set and `ZELLIJ` is not; with both set it is 1001 and
  names both, as send-panes-zellij left it.
* **Out of scope:** other tmux sessions of the server (`-a`); kitty
  and wezterm lists.
* **Split roles: yes**, for the same reason as send-panes-zellij: a
  program's output decides where text is pasted, and it is drawn. It
  is small: the first agent writes the parser's properties and the
  stub tests. **Points:** 3 (2 as first sized; the marker format and
  the resolving of a `-t` target came with the adjustment to tmux's
  line output). **Model:** opus for the tests, sonnet for the
  implementation.

## Acceptance criteria

- [x] Property test: for any panes whose command, directory, title
      and window name are any strings that do not hold the call's
      marker, the parser gives back exactly those panes from the text
      tmux would print for them (line breaks, tabs and `%7`-like text
      in a title or a directory change nothing).
- [x] Property test: for any text, the parser returns panes or an
      error and never panics; every pane it returns has an id of the
      shape `%N`; text cut anywhere, or with a record of the wrong
      number of fields, is an error and gives no pane.
- [x] Two list calls use different markers, and the marker is one
      part of the one `-F` argument.
- [x] Against a stub `tmux` printing a recorded list of four panes
      (a `claude`, a shell, a dead pane, the viewer's own):
      `user.send_panes tool=tmux` runs `list-panes -s -F …`, and its
      `panes` are the `claude` pane and then the shell.
- [x] `user.send_pane tool=tmux pane=%3` pairs when `%3` is listed
      and records its command; `%9` is 1004 `send.pane_gone`; the
      viewer's own is 1001 `send.own_pane`. `pane=work:1.2` asks the
      stub `display-message -p -t work:1.2 '#{pane_id}'` and pairs
      with the id it answers.
- [x] A send after pairing calls the list, then `load-buffer`, then
      `paste-buffer … -t %3`. With the pane gone or dead it fails
      with `send.pane_gone`, with another command `send.pane_changed`,
      and the stub saw no `load-buffer` in either case.
- [x] A title with an escape sequence is shown made safe, and a pane
      whose title is `claude` and whose command is `bash` sorts as a
      shell.
- [x] Ignored test (`cargo xtask mux-smoke`), against a private tmux
      server with two panes: the list shows the other pane with its
      command and directory; a pane whose directory name holds a tab
      and a line break is listed once, with its own id; after the
      paired pane's program is replaced by another, the send fails
      with `send.pane_changed`.
- [x] The documentation's tmux part shows the list and the pairing,
      and says what tmux reports as the command.

## Execution notes

* **Crates:** pathlamp-ext (`panes.rs`: the tmux format, marker and
  parser; the marker's random digits are given to the pure function
  by its caller), pathlamp-core (`commands/send.rs`: tmux in
  `user.send_panes`, in the job form of `user.send_pane` and in the
  check before a send).
* **Commands:** none new; `user.send_panes`, `user.send_pane` and the
  tmux sends gain tmux's list call.
* **Docs:** `docs/configuration.md` ("Sending to a terminal");
  `docs/research/external-scripting.md`, section 2 (the format
  fields, confirmed); `cargo xtask docs`.
* **Depends on:** send-panes-zellij; the orchestrator's contract rows
  (notes, "The pane is chosen per viewer, 2026-12-08").
* **Model:** opus for the tests, sonnet for the implementation.

## As built (2026-12-15)

* `pathlamp-ext/src/panes.rs`: `tmux_marker` (`~` + 16 hex digits + `^`),
  `tmux_list_call` (the format is the marker, then each of the six
  fields followed by the marker), `parse_tmux` (output cut at the marker:
  7 markers per record, the text between records only a line feed, the
  last record's line feed optional; fields made safe as `parse_zellij`
  makes them; dead and own panes left out), `is_tmux_id`, and `rows_for`
  (the first line names the tool; `rows` takes it from the first pane's
  id and is the wrapper the existing tests call). `find` takes `%N` by
  exact match only, and `order` sorts a `%N` by its number.
* `commands/user.rs`: `run_calls_chained`: one `Inspect` for each of the
  first calls, in order; `Flow::Retarget` replaces an argument of the
  calls after it (the `-t` target by the id it was resolved to).
  `run_calls_inspecting` is the one-inspection case. The cleanup rule
  ("not when the first call failed") counts the send's own calls: the
  inspected list before them does not count, so a failing `load-buffer`
  starts no `delete-buffer`.
* `commands/send.rs`: pairing and the pre-send check are for zellij and
  tmux (`pair`, `checked_send`, `Listing`); `recorded` is kept per tool;
  `user.send_panes` picks tmux when only `TMUX` is set, and with both or
  neither set it is 1001 `send.no_pane_list` with `tools` `["tmux",
  "zellij"]`. A `-t` target that is not `%N` is resolved by `tmux
  display-message -p -t TARGET '#{pane_id}'` as the first call of the job;
  an answer that is not one `%N` is 1004 `send.pane_gone`; the viewer's
  own pane is 1001 `send.own_pane` in a pairing and 1004
  `send.pane_gone` in a send. The marker's digits come from std's
  `RandomState` hashed with the clock, the process id and a counter; no
  new dependency.
* Docs: `docs/configuration.md` (tmux in "Sending to a terminal", and
  what `pane_current_command` reports), the generated command reference.
  `docs/research/external-scripting.md` section 2 not touched.
* Ignored smoke tests against tmux 3.8 and zellij: pass.
