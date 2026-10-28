# User commands

As a script author
I want to declare an external program in my configuration
so that it becomes callable as user.<name> from keys, the prompt and
scripts, exactly like any built-in command.

## Refinement

* `[commands.<name>]` in TOML, fields `run`, `mode`, `stdin`, `stdout`,
  `timeout`, exactly as `command-api.md`'s Extension section. Loaded
  through `codeless-config`'s existing TOML/profile layering, not a
  second config mechanism.
* Registers as `user.<name>` in the `codeless-command` registry at
  session start. `<name>` must already be a valid snake_case
  identifier; a bad name is rejected at load, with the offending config
  key in the error, not registered as a broken command.
* This story implements `mode = "async"` only, and it is the default
  when `mode` is omitted, per the contract. `filter` and `foreground`
  are the next stories' work and are out of scope here, though the
  config schema already accepts all three values so later stories need
  no schema migration.
* `run` is split on whitespace into the program and fixed arguments,
  with no shell and no placeholders, as `nav.external_command` and
  `clipboard = "command:<cmd>"` are. The program is resolved at each
  invocation: `~` and an absolute path as written, a bare name on
  `$PATH`, never against the working directory or the project root. A
  program that is not there, or cannot be started, returns error 1004
  (`user.program_missing`), not a panic or a silently swallowed
  failure.
* The command runs with the reader's own authority: no sandboxing, no
  privilege check, and the shipped documentation says so plainly, per
  the milestone's design note.
* Two `[commands.*]` entries with the same name across layered profiles
  resolve the way config options already do: the later layer wins
  (base → profile → user), the same layering principle
  `docs/architecture.md`'s Keys section describes for keymaps.
* Out of scope: context passing and output handling (this milestone's
  later stories); this story proves declaration and async registration
  only.

## Adjusted (2026-10-18, against the code)

* **What exists and is reused.**
  * There is no `codeless-ext` crate yet; this story creates it
    (`crates/codeless-ext`, in the workspace `members` and
    `[workspace.dependencies]` of the root `Cargo.toml`). The crate
    table lets it depend on `codeless-command` only; of the external
    crates it needs `toml`, `serde` and `serde_json`, all in the
    stack table and `THIRD-PARTY.md`, so no new third-party line. Like
    `codeless-keymap`, it parses text and does no I/O: the TOML of a
    configuration file comes in, declarations and issues with their
    lines come out (`toml::Spanned`, as `codeless_config::file` uses
    for its line numbers).
  * Running a program is `codeless-platform`'s already:
    `crates/codeless-platform/src/spawn.rs::start(argv)` (no shell, one
    argument per element, null stdio, its own process group on Unix,
    a detached reaper thread), used by the tui for
    `nav.external_command`, and `signals::send_to_group(group, signal)`
    (`signals.rs`). This story adds beside `start` a `spawn::run` for
    a program whose standard streams codeless owns: the argv, extra
    environment variables (`OsString` pairs), what its stdin is
    (bytes, closed, or inherited), whether stdout and stderr are
    captured or inherited, its own process group on Unix; it returns a
    handle with the child's pid and group, `wait` and, for the next
    stories, `wait_timeout` and `kill_group`. Stdout and stderr are
    read on threads of their own and stdin written on one, so a
    program that fills a pipe never deadlocks. Only this crate has
    `cfg(unix)` (hard rule); `std::process` itself is portable.
  * Configuration: `codeless_config::Options::apply_toml`
    (`crates/codeless-config/src/file.rs`) flattens tables to option
    names and reports `no option \`commands.word_count.run\`` for
    anything it does not know. The `keys` table is the precedent for a
    reserved table (`KEYS_TABLE`: a sub-table under it is skipped).
    `commands` and `hooks` become reserved the same way; this story
    adds `commands`, hooks adds `hooks`.
  * The files' texts: `codeless_core::config_files::load`
    (`crates/codeless-core/src/config_files.rs`) keeps only the user
    file's text (`ConfigLoad::user_file`), for the `[keys.<context>]`
    tables that `commands/keys.rs::apply_user_file` reads from it. The
    refinement's layering (base → profiles → user) needs the text of
    every file applied: `ConfigLoad` gains `files: Vec<UserFile>` in
    layer order (the user file last); `user_file` stays as it is.
  * Registration: `Session::with_config`
    (`crates/codeless-core/src/session.rs`) is where configuration
    reaches the registry after `register_all` (`apply_user_keys`,
    `apply_rules`); `apply_user_commands` joins them. The discovery
    document is built once in `commands/mod.rs::register_all`
    (`discovery::build`) and served from the `Discovery` slot by
    `rpc.discover`; a command registered after it is missing from
    `rpc.discover`, so the registration refreshes the slot (a
    `commands::refresh_discovery(registry)` that `register_all` uses
    too). Names are checked by `Registry::is_valid_name`
    (`namespace.verb`, each segment `[a-z][a-z0-9_]*`), which `user.`
    plus the key satisfies exactly when the key does; the load check
    is the same rule on the key, reported as a `ConfigIssue` with the
    file and the line, as a bad `[keys.<context>]` entry is.
  * Reload: `config.reload` (`commands/config.rs`) replaces the user
    key layer and the rules; it replaces the user commands too, which
    needs `Registry::unregister(name)` in `codeless-command` (there is
    none today; `session.unregister` of ext 5 needs it as well). The
    `user.*` set is replaced wholesale and the discovery slot
    refreshed (question 4 of the milestone).
  * The handler is a job (`crates/codeless-core/src/jobs/mod.rs`):
    `jobs::register` gives a handler only the `Jobs` slot, so the
    handler is a `register_with_context` one, as `sym.index` is
    (`commands/sym.rs::start_index`), that reads the declaration from
    the `UserCommands` slot and spawns the work with
    `other_state::<Jobs>()`. The job's command is `user.<name>`, so
    the framework publishes `user.finished` for it; `job.status`,
    `job.cancel`, `job.list` and `--wait` work with no further code.
  * Black-box tests of the binary: `crates/codeless/tests/run.rs` and
    `ctl.rs` show the pattern (a temp `HOME` and `XDG_CONFIG_HOME`,
    `--config`, `--no-query`); `serve.rs` starts a headless session.
    Fixture scripts are `#!/bin/sh` files written by the test into a
    temp directory and made executable.
* **What the story got wrong or left open.**
  * "`run` is resolved once at registration" contradicted "a `run`
    that does not resolve at invocation time returns 1004"; the
    refinement now resolves at each invocation (question 2). `run` is
    a program with fixed arguments, split on whitespace, no shell: the
    story said "a path" and left arguments open.
  * The second criterion ("returns before the script exits") is true
    of every job; what proves async is that the dispatch returns a
    job handle (`{job, state: "running"}`) and `job.status` later
    shows it `done` with the program's exit status. The result of a
    user command's job is `{exit, stdout, stderr, truncated}` (each
    stream captured up to 1 MiB; question 5); this story fills `exit`
    and the raw streams, output-handling interprets them.
  * The third criterion ("the same observed timing") compared
    timings; it now compares the declaration two loads produce.
  * Stdin: until context-passing, the child's stdin is closed
    (`stdin = "none"` behaviour); the terminal's stdin is never
    inherited by an `async` child.
  * Layout, so that wave 2's three stories edit different files:
    `crates/codeless-core/src/commands/user.rs` (registration, the
    `UserCommands` slot, the handler and the job; the mode branch),
    `commands/user_context.rs` (the environment and the stdin of a
    run; this story: `CODELESS_SOCKET` and `CODELESS_SESSION` left
    unset, stdin closed), `commands/user_output.rs` (the result from
    the finished program; this story: the raw shape). The library
    side: `crates/codeless-ext/src/declare.rs` (the tables, the five
    fields, the name rule, the issues), `lib.rs`.
* **Files touched:** `Cargo.toml` (members, workspace dependency),
  `crates/codeless-ext/{Cargo.toml,src/lib.rs,src/declare.rs}` (new),
  `crates/codeless-platform/src/spawn.rs`,
  `crates/codeless-config/src/file.rs`,
  `crates/codeless-command/src/registry.rs` (`unregister`),
  `crates/codeless-core/Cargo.toml` (`codeless-ext`),
  `crates/codeless-core/src/config_files.rs`, `session.rs`,
  `commands/mod.rs`, `commands/config.rs` (reload),
  `commands/user.rs`, `commands/user_context.rs`,
  `commands/user_output.rs` (new), tests under
  `crates/codeless-core/tests/` and `crates/codeless/tests/`,
  `docs/configuration.md` (a section "User commands": the table, the
  five fields, the authority warning), `docs/architecture.md` and
  `docs/command-api.md` only by the orchestrator (question 1).
* **Split roles:** none (no sanitising, no source mapping, no
  main-loop change).
* **Points 5 → 6**: the crate, the reserved table, the texts of every
  layer, the discovery refresh and `unregister` are all new to the
  story.
* **Model:** opus.

## Acceptance criteria

- [x] A `[commands.word_count]` entry with `run` pointing at a fixture
      script registers `user.word_count`, present in `rpc.discover`'s
      command list under the `user` namespace, with a description that
      names the program.
- [x] `codeless ctl user.word_count` for a fixture script that sleeps
      returns a job handle (`{job, state: "running"}`) at once;
      `job.status` on it is `running` while the script sleeps and
      `done` afterwards, with `exit` 0 in the result; `job.list` names
      the command `user.word_count`.
- [x] Omitting `mode` gives the same declaration as `mode = "async"`:
      the two loads register the same command with the same
      description, and both run the fixture as a job.
- [x] A command name containing an uppercase letter, a dot or a
      leading digit is rejected at config load as a configuration issue
      naming the file, the line and the offending TOML key; the other
      commands of the file still register; `[commands.*]` and the five
      fields produce no `no option` issue.
- [x] `codeless ctl user.missing_binary` for a `run` whose program does
      not exist returns error 1004 (`user.program_missing`) at dispatch,
      not a job; a bare program name is looked up on `$PATH` and never
      found in the working directory.
- [x] A `[commands.x]` in `base.toml` and another in the user file
      register one `user.x`, the user file's; after the user file is
      changed and `config.reload` runs, `user.x` runs the new program,
      a command removed from the file is -32601, and `rpc.discover`
      lists the set in effect.

## Execution notes

* **Crates:** codeless-ext (new), codeless-config, codeless-command,
  codeless-platform, codeless-core.
* **Commands:** adds `user.*` (one per configured entry; none
  pre-declared).
* **Depends on:** none.
* **Model:** opus.
