# Scripting guide

As a script author
I want a guide to the command API, beside the generated command
reference
so that I can drive codeless from bash, Python or anything else
without reading the Rust source.

## Refinement

Adjusted on 2026-10-31 against the code. The generator is its own
story, [The generated command reference](command-reference.md); this
story is the prose, the scripts it shows and the tests that keep the
two honest. It starts after that story is merged.

* **The file** is `docs/scripting-guide.md`, linked from `README.md`
  and the user guide. It links to `docs/commands.md` for every
  command and never lists commands by hand.
* **The framing device**, stated at the start: there is no embedded
  scripting language; every feature is a named command with JSON
  parameters, reachable the same way from a key, the prompt (`:`)
  and a script (`docs/command-api.md`, "The idea").
* **Covers**, reusing what `docs/command-api.md` already defines
  rather than inventing a parallel set: the three layers
  (primitives, session, view) with one worked example each; `codeless
  run` (a fresh core for one command, no server, nothing watched)
  against `codeless ctl` (a running session through its socket) and
  `codeless serve --headless --session NAME --size WxH`, since the two
  look alike and behave differently; `KEY=VALUE` parsing (JSON when
  valid, else a string), `--json`, `--raw`; the exit statuses 0, 1, 2
  and 3; `--batch`; `--stream` and `events.subscribe` on its own
  connection; jobs (`{job, state}` at once, `--wait`, `job.status`,
  `job.wait`, `job.cancel`); `view.render --raw` as the screen in a
  test; `session.list` and `--session`; user commands and hooks in
  one paragraph with a link to `docs/configuration.md`, since a
  script can be the other side of a hook (`stdout = "commands"`).
* **Every example is a checked script.** The guide shows the five
  scripts that exist under `examples/scripts/` (`batch.sh`,
  `events-stream.sh`, `open-count.sh`, `render.sh`,
  `search-tree.sh`), each with its expected output, and `lib/common.sh`
  as the pattern for a script's own server (`start_server`, `ctl`,
  `session.close` on exit). A sixth, `jobs.sh` (`job.status` on a
  running job, then `job.wait`), only if the jobs section needs
  output the five do not show. The guide's fenced blocks that show a
  script start with `# examples/scripts/NAME.sh`; a test checks every
  command line of such a block is in that script and every output
  line shown is in `NAME.expected`. `cargo xtask scripts` runs them
  all in `ci`. No `jq` in a checked example (CI has none); a note may
  say `jq` is handy.
* **A "Words used" section** (Andreas, 2026-10-31), as in the user
  guide, for the scripting terms, each the bold first words of its
  entry: command and namespace, the dispatcher, session and socket
  (`<runtime dir>/codeless/NAME.sock`), `codeless run` against
  `codeless ctl`, job and job handle (`{job, state}`, `--wait`,
  `job.wait`), event and subscription (and `seq`, the gap a dropped
  event leaves), hook, user command, layer, stability, and why a long
  command is a job: no command holds the main loop longer than a
  frame (one redraw, a time budget), so a search returns a handle at
  once and the viewer never freezes.
* **Python** gets one short example, a socket client sending one
  JSON-RPC line and reading one back, as prose only: not a checked
  script (no Python in `ci`), and the guide says so.
* **Out of scope:** documenting the `git`, `sym` or `web` commands
  beyond what `docs/commands.md` generates; the user interface; the
  wire protocol's details beyond what a script needs (they stay in
  `docs/command-api.md`).

## Acceptance criteria

- [x] `docs/scripting-guide.md` exists, is linked from `README.md`
      and the user guide, links to `docs/commands.md`, and lists no
      command by hand (a test asserts the guide has no table whose
      header is `Command`).
- [x] Every script the guide shows is one of `examples/scripts/*.sh`
      and passes under `cargo xtask scripts`; a test asserts every
      command line in the guide's `# examples/scripts/NAME.sh` blocks
      is in that script and every output line shown is in
      `NAME.expected`.
- [x] The guide's `--batch` example is `batch.sh`: one JSON-RPC
      response per request line, an unknown command answered with an
      error response and not a failure of the batch (its expected
      file shows all three).
- [x] The guide's events example is `events-stream.sh`: a
      subscription with `--stream` on one connection, `doc.open` on a
      second, and the `doc.opened` notification read with a timeout.
- [x] A test asserts that every `namespace.verb` token in the guide's
      prose and code is either a command `docs/commands.md` lists or
      an event name of `docs/command-api.md`'s list (`doc.opened`,
      `doc.reloaded`, `nav.moved`, `search.progressed`,
      `search.finished`, `sel.changed`, `job.finished`,
      `session.closing`, `sym.upgraded`).
- [x] The "Words used" section defines every term listed in the
      refinement (a test checks each term is a bold entry there).

## Execution notes

* **Crates:** codeless (tests only). Files: `docs/scripting-guide.md`,
  `README.md`, `examples/scripts/jobs.sh` and `.expected` if needed,
  `crates/codeless/tests/scripting_guide.rs`.
* **Commands:** none new.
* **Depends on:** command-reference.
* **Model:** sonnet.
* **Points:** 3.
* **Split roles:** no.

## As built

* `docs/scripting-guide.md`, linked from `README.md`: "Words used"
  (command, namespace, dispatcher, session, socket, `run`, `ctl`,
  layer, stability, job, job handle, frame, why a long command is a
  job, event, subscription, `seq`, user command, hook), the three
  layers, `run` and `ctl` (`render.sh`), arguments, output and exit
  status (`open-count.sh`), a server of your own (`lib/common.sh`),
  `--batch` (`batch.sh`), events (`events-stream.sh`), jobs
  (`search-tree.sh`), the screen as text, sessions, user commands and
  hooks (a paragraph linking `configuration.md`), and Python (prose
  only, unchecked).
* No `jobs.sh`: a running job's state races the worker, so its output
  is not stable; `job.status` and `job.wait` are shown in prose
  (release 3 question 5).
* `crates/codeless/tests/scripting_guide.rs` (7 tests): each
  `# examples/scripts/NAME.sh` and `.expected` block matches its file
  (an output block may leave lines out); every command token in the
  prose is in `docs/commands.md`, the fixed events or the error kinds
  (fenced `python` blocks skipped); the "Words used" terms.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1.
