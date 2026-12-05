# Recipe: an agent hook that drives codeless

As a reviewer of agent-written code
I want an agent that supports hooks to tell codeless directly where it
just edited
so that following is exact and immediate, without waiting on a
filesystem watcher.

## Refinement

* Documents and ships a recipe for agents with a hook mechanism (this
  track's research uses Claude Code as the running example throughout):
  a small script the agent runs after each file edit, calling
  `codeless ctl nav.goto path=<file> line=<line>` — an existing
  layer-2 command, not a new one.
* This is the alternative to change-feed/follow-mode for agents that
  cooperate directly: no filesystem watching, no debounce, and the jump
  lands exactly on the edited line rather than wherever the watcher's
  coarser location lands.
* The recipe script reads the agent's own hook payload (file path and,
  where the agent provides it, a line number) and resolves
  `$CODELESS_SOCKET`/`$CODELESS_SESSION` the same way any external
  command does, so it works whether the agent runs alongside codeless
  in the same shell session or in another pane of the same multiplexer.
* Out of scope: the hook payload format for any specific agent beyond
  what the documented recipe assumes; each agent's own hook system is
  called out in the docs as unverified beyond that assumption.

## Adjusted (2026-10-28, against the code)

* **What exists and is reused.** `nav.goto path= line=`
  (`crates/codeless-core/src/commands/nav.rs`) opens any readable
  file (`resolve_path`, `load`), a binary one failing with 1003
  `fs.binary_file`; it has no "outside the project root" refusal, so
  the criterion that relied on one is replaced. `codeless ctl`
  (`crates/codeless/src/ctl.rs`) finds the session by `--socket`,
  `--session`, `CODELESS_SOCKET`, else the only session running: an
  agent's hook is not a child of codeless, so the last rule is what
  the recipe relies on, and the documentation says to set
  `CODELESS_SOCKET` or `--session` when more than one runs. The
  line: Claude Code's `Edit` payload has `old_string` and
  `new_string`, no line; the script finds the first line of
  `new_string` in the file (`grep -nF -m1`) and goes there, else to
  line 1. The script is POSIX `sh` with `jq` for the JSON; the
  documentation says so. Shipping is question 5 of the milestone: a
  file in the repository, shown in the documentation, run by the
  suite.
* **What the story got wrong or left open.** The 1003 criterion
  (above); "exits non-zero" is "exits 0 and does nothing" for every
  failure, since a hook that fails shows as an error in the agent;
  "where the agent provides a line" is "found from the new text".
  The ⚠️: the payload's shape (`PostToolUse` on `Edit`, `Write`,
  `MultiEdit`; `tool_input.file_path`) is what the recipe assumes
  and Andreas checks on his Claude Code.
* **Files touched:** `scripts/recipes/follow-claude-code.sh` (new),
  `docs/configuration.md` (the recipe in "Following an agent": the
  script in full, the hook configuration for Claude Code, `jq`,
  several sessions), a test under `crates/codeless/tests/`.
* **Split roles:** none; the path goes to `codeless ctl` as one
  argument, never through `eval` or an unquoted expansion, which the
  review checks.
* **Points 3 → 2**: a script, a section and two tests.
* **Model:** sonnet.

## Adjusted (2026-11-15, against the code)

Supersedes the 2026-10-28 section where the two differ.

* **Still so.** `nav.goto` and the way `codeless ctl` finds the
  session are as they were. `scripts/recipes/` does not exist yet;
  `scripts/` holds one script. `cargo xtask scripts` runs only
  `examples/scripts/*.sh`, so the recipe is not picked up by it and
  needs no `.expected` file.
* **Stale.**
  * "`codeless ctl nav.goto path=<file> line=<line>`, one parameter
    value each": a `KEY=VALUE` value is read by `parse_command_args`,
    and a file named `12` or `true`, or one with `=` in its name,
    should not depend on how. The script builds the parameter object
    with `jq` (`jq -n --arg path … --argjson line …`) and runs
    `codeless ctl nav.goto --json "$params"`. Nothing from the
    payload is ever a word the shell splits or a `KEY=VALUE`.
  * "A test under `crates/codeless/tests/`": it needs `jq` and `sh`.
    The check jobs of `.gitlab-ci.yml` (`linux-glibc`, `linux-musl`,
    `linux-no-tree-sitter`) run on `rust:1`, which has no `jq`; only
    the publish job installs it. The story adds the install line to
    the three jobs, and the test fails with a message that names
    `jq` when it is missing; it does not skip. The test is for unix,
    as `crates/codeless/tests/hooks.rs` is.
  * "The line: the first line of `new_string` in the file": kept as
    the fallback. If the payload has the place itself
    (`tool_response.structuredPatch[0].newStart`, part of the ⚠️
    check), the script uses it first. For `Write` (`tool_input.content`,
    no `new_string`) the line is 1.
* **New since then.** `docs/configuration.md` has no section for this
  milestone yet. This story, first to merge, opens "Following an
  agent" with the recipe; change-feed and follow-mode add to it.
* **Files touched:** `scripts/recipes/follow-claude-code.sh` (new),
  `docs/configuration.md` (the new section), `.gitlab-ci.yml` (`jq`
  in three jobs), `crates/codeless/tests/follow_recipe.rs` (new).
* **⚠️ Blocks the merge, not the dispatch:** Andreas runs the recipe
  on his Claude Code, and the documentation says what the payload
  held (the notes list what to look at).
* **Split roles:** none.
* **Points:** 2, unchanged.
* **Model:** sonnet.

## Acceptance criteria

Corrected 2026-11-15.

- [ ] The recipe script, given a fixture payload naming a file and a
      new text on stdin, runs `codeless ctl nav.goto --json` with one
      JSON object holding that path and the line where the text
      starts (a stub `codeless` on `PATH` captures the arguments); a
      payload that carries the patch's start line gives that line.
- [ ] A path with a space, a quote, an `=` and a `$`, and a file
      named `12`, arrive in the object unchanged, and nothing in the
      payload is run.
- [ ] Against a running `codeless serve --headless` session, the
      script moves the session's current location to the given file
      and line (`nav.history` shows the new entry), exercised through
      `codeless ctl`.
- [ ] A payload without a file path, or naming a file that does not
      exist, makes the script exit 0 with no call; a `nav.goto` that
      fails (a binary file, 1003 `fs.binary_file`) leaves the script's
      exit status 0 too, and so does a machine without `jq` or with
      no session running, so the agent is never blocked by the
      viewer.
- [ ] The recipe works with no `user.follow`/`user.changes` state
      active, proving it needs neither of the other stories at
      runtime.

## Execution notes

* **Crates:** none (a script under `scripts/recipes/`, documentation,
  a CI line and a test).
* **Commands:** none (uses nav.goto, already in the catalogue).
* **Depends on:** none within this milestone; usable independently of
  change-feed and follow-mode.
* **Model:** sonnet.

## As built

* `scripts/recipes/follow-claude-code.sh`: POSIX `sh`, `set -eu`.
  Reads the payload with `cat`, extracts each field with `jq -j` and
  a trailing `x` sentinel (so a newline that ends a path survives
  command substitution), makes a relative path absolute with `$PWD`,
  requires `[ -f "$file" ]`, and builds `{path, line}` with
  `jq -n --arg path … --argjson line …`, then runs
  `codeless ctl nav.goto --json "$params"`. Line: a positive integer
  `tool_response.structuredPatch[0].newStart`, else the first match of
  the first line of `tool_input.new_string` (`grep -nF -e … -- file |
  head -n 1`), else 1 (so `Write` and a text not found give 1). Every
  failure exits 0 with no output (no `jq`, no `codeless`, bad JSON,
  no file, `nav.goto` failing).
* `docs/configuration.md`: new section "Following an agent" (the
  script in full, the `settings.json` hook, sessions, the fields it
  reads, the security note). A test checks that the section holds the
  script as it is.
* `.gitlab-ci.yml`: `jq` installed in `linux-glibc`, `linux-musl`
  (added to its `musl-tools` line) and `linux-no-tree-sitter`.
* `crates/codeless/tests/follow_recipe.rs`: fake `codeless` on `PATH`
  records arguments (NUL-separated) and stdin; hostile paths and new
  texts (spaces, quotes, `=`, `$(…)`, backticks, `;`, `*`, leading `-`,
  `--json`, newlines, ESC, tab, bidi control) arrive unchanged and no
  `pwned` file appears; the real binary against `serve --headless`
  (`nav.history` shows the entry at line 4); no `jq` on `PATH`; no
  session. The tests fail naming `jq` when it is missing.
* **Differences from the story.** `nav.goto` does not refuse a binary
  file today (the 2026-10-28 section said 1003 `fs.binary_file`, which
  is `dir.enter`/follow); the "nav.goto fails" criterion is tested with
  a file that exists but is unreadable (`doc.unreadable`, 1003). The
  "no `user.follow`/`user.changes` state" criterion holds trivially:
  the script calls only `nav.goto`, and every test runs with neither.
* **Payloads checked against real Claude Code 2.1.337 on 2026-12-05.**
  `structuredPatch[0].newStart` is the start of the hunk, which
  includes up to three leading context lines, so the first version
  landed up to 3 lines above the edit. The script now goes to
  `newStart` plus the leading `lines` entries that start with a space
  (a missing or non-string `lines` gives `newStart`). A `Write` that
  creates a file has `structuredPatch: []`, so it goes to line 1.
