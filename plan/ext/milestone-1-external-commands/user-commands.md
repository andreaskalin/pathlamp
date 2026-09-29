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
  are the next story's work and are out of scope here, though the
  config schema already accepts all three values so later stories need
  no schema migration.
* `run` is resolved once at registration (via `$PATH`, or as an
  absolute or `~`-relative path). A `run` that does not resolve to an
  executable at invocation time returns error 1004, not a panic or a
  silently swallowed failure.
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

## Acceptance criteria

- [ ] A `[commands.word_count]` entry with `run` pointing at a fixture
      script registers `user.word_count`, present in `rpc.discover`'s
      command list under the `user` namespace.
- [ ] `codeless ctl user.word_count` spawns the fixture script and
      returns before the script exits (the dispatch call completes in
      well under the script's own sleep time).
- [ ] Omitting `mode` behaves identically to `mode = "async"` (the same
      test run both ways shows the same observed timing).
- [ ] A command name containing an uppercase letter or a dot is
      rejected at config load, with the offending TOML key named in the
      error message.
- [ ] `codeless ctl user.missing_binary` for a `run` path that does not
      exist returns error 1004.

## Execution notes

* **Crates:** codeless-ext, codeless-config, codeless-command,
  codeless-core.
* **Commands:** adds `user.*` (one per configured entry; none
  pre-declared).
* **Depends on:** none.
* **Model:** opus.
