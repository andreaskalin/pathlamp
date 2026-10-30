# The socket for every program

As a reader whose link opener or clipboard program is a script
I want it to get `CODELESS_SOCKET` and `CODELESS_SESSION` as user
commands and hooks do
so that `command-api.md`'s promise holds: the two are exported to
every program codeless starts.

## Refinement

* **Found** after ext 1 context-passing (2026-10-29; moved from the
  backlog). `docs/command-api.md`'s Discovery row says the two
  variables reach every program codeless starts. Today only user
  commands and hooks get them (`codeless-core/src/commands/user.rs`,
  from the session's `SocketSlot`, set by `Session::set_socket`).
  Two other places start programs without them:
  * `codeless_platform::spawn::start` (`crates/codeless-platform/src/spawn.rs`),
    called by the link opener's `command` action
    (`crates/codeless-tui/src/external.rs`, `nav.external_command`);
  * the clipboard's program pipe (`crates/codeless-platform/src/clipboard.rs`,
    `Command::new(program)`), reached through `clip.copy`
    (`crates/codeless/src/clip_commands.rs`).
* **The rule as for user commands:** a variable whose value does not
  exist is left unset, never set empty. With no socket (`--no-socket`,
  a failed bind, `codeless render`) neither is set.
* The platform functions take the environment as a parameter (for
  example a list of name and value pairs); they do not read the
  session. The callers get the pairs from the session through a plain
  Rust accessor beside `Session::set_socket`, not a command. **No
  contract change:** `session.info`'s result stays as it is. If the
  tui cannot reach the session's slot without a new command or a new
  result field, stop and report.
* `crates/codeless-tui/src/window_tests/oracle/external.rs` is a test
  oracle copy of `external.rs`; keep it in step only if its tests
  require it.
* Tests: a program that writes its environment to a file, started by
  each path, in a session with a socket and in one without.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] In a session with a socket, the program of `nav.external_command`
      started on a link gets `CODELESS_SOCKET` and `CODELESS_SESSION`
      with the session's values; with no socket, neither is set.
- [ ] The same for a clipboard program that `clip.copy` pipes to.
- [ ] `spawn::start` and the clipboard pipe each have a platform test
      that the environment given reaches the child.

## Execution notes

* **Crates:** codeless-platform, codeless-core (the accessor),
  codeless-tui, codeless (the binary's clipboard commands).
* **Commands:** none new.
* **Depends on:** context-passing.
* **Model:** sonnet.
