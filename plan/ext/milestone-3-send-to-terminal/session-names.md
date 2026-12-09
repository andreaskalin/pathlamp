# Viewer names a person and an agent can tell apart

As a reader with several viewers, and as an agent asked to look at
what the reader has open
I want every viewer to have a readable name, to be able to change it,
and to see which project and file each viewer shows
so that `codeless ctl --session NAME` can be aimed at the right
viewer without reading process ids.

## Refinement

* **Background.** An agent learns what the reader looks at by asking
  a viewer (`codeless ctl sel.get`, `session.info`), only when asked
  (P92 in `docs/decisions.md`). With several viewers running,
  `codeless ctl` refuses to guess and lists them. A viewer started
  without `--session NAME` is named by its process id, so that list
  reads `41233, 41980, 52011`, and `session.list` gives only names
  and socket paths. Andreas runs several viewers and several agents
  in one project folder (2026-12-08), so a name from the folder alone
  is not enough either: a viewer must also be renameable while it
  runs (`review`, `plan`), and the list must say what each shows.
* **The default name.** Without `--session`, the name is made from
  the project folder: the last part of the project root of the first
  file named on the command line (as `fs.root` finds it), else of
  the working directory. It is made plain: letters, digits, `.`, `_`
  and `-` stay, every other character becomes `-`, a leading `.` or
  `-` is dropped, at most 32 characters are kept, and an empty result
  is `codeless`. A folder's name is text from outside (a cloned
  repository chooses it), and it becomes a file name and a word in
  lists an agent reads, which is why it is cut down this hard.
* **When the name is taken** by a running session, the default goes
  on to `NAME-2`, `NAME-3` and so on, the first that is free; a stale
  socket file is replaced as today. Finding a free name and binding
  it happen under the runtime directory's lock, so two viewers
  starting at once get different names. A name given with `--session`
  is never changed: taken is an error, as today. If no name can be
  bound after `NAME-99`, or the path is too long for a socket, the
  process id is the name.
* **`session.rename name=NAME`** renames the running session. The
  name is checked as `--session` checks it (a plain file name); a
  name a running session has is 1003 `session.name_taken`, the
  session's own name is no change. The socket file is renamed under
  the directory's lock, so connected clients stay connected and a
  new `codeless ctl --session NAME` finds it at once. `session.info`,
  and `CODELESS_SESSION` and `CODELESS_SOCKET` of programs started
  after it, give the new name; a program started before keeps the old
  path in its environment, which no longer exists (said in the
  documentation). Every exit that removes the socket file (the normal
  one, a panic, `SIGTERM`, `SIGHUP`) removes it under its new name.
  In a session without a socket (`--no-socket`, `codeless run`) it is
  1004. Whether a renamed socket file goes on accepting connections
  on macOS as on Linux is confirmed by the test there (CI).
* **`session.info` gains `root`**: the project root of the current
  document, else of the working directory.
* **`session.list` says what each viewer shows.** For each running
  session: `name`, `socket`, and `root` and `current` (the current
  document's path, or null), asked of the session with
  `session.info`. `codeless ctl` waits at most half a second for each
  and asks them at the same time; a session that does not answer in
  time, or is of a version without `root`, is listed with its name
  and socket only. The refusal "several sessions are running" lists
  the names as before.
* **Names are not secrets and not permissions.** Any program of the
  same user can open any session's socket; the name only says which.
  The socket's directory and modes are unchanged.
* **Out of scope:** showing the viewer's name on its screen (a
  question for Andreas, in the notes); a `last input` time per
  session; an event for a rename; Windows, where the endpoint is not
  built yet (the name rules are pure and hold there).
* **Split roles:** none by the guide's triggers. It touches the
  socket and the exits that remove it, which is why the model is
  opus. **Points:** 5 (3 as first sized: the default name and the
  list are 3; renaming a bound socket, with every exit path that
  removes the file, is 2 more). It can be split there if it grows.
  **Model:** opus.

## Acceptance criteria

- [x] Property test: for any folder name, the default name is
      accepted as a session name (`socket_path_in`), holds only
      letters, digits, `.`, `_` and `-`, does not start with `.` or
      `-`, is 1 to 32 characters long, and making a default name of
      it again changes nothing.
- [x] `codeless FILE` started in a project folder `my project`
      without `--session` has the session name `my-project`
      (`session.info`), and its socket is `my-project.sock`. A second
      one started there is `my-project-2`, and after the first has
      quit a third is `my-project` again. `codeless serve --headless`
      in that folder follows the same rule.
- [x] Twenty viewers started at once in one folder have twenty
      different names, and each answers `codeless ctl --session NAME
      session.info` with its own name.
- [x] `--session review` while a session `review` runs fails as it
      does today, and names no other session.
- [x] `codeless ctl --session my-project session.rename name=review`:
      `codeless ctl --session review session.info` answers with the
      name `review`; `--session my-project` finds no session; the
      connection that sent the rename gets its answer and can send
      another command; a user command started after it has
      `CODELESS_SESSION=review` and a `CODELESS_SOCKET` that exists.
- [x] `session.rename` to the name of another running session is 1003
      `session.name_taken`, and both sessions answer under their old
      names. `name=a/b`, `name=..` and an empty name are 1001. The
      session's own name succeeds and changes nothing.
- [x] After a rename, each of quitting, `session.close`, `SIGTERM`
      and `SIGHUP` leaves no socket file of the old or the new name
      behind, and a socket file another session has bound under the
      old name since is left alone.
- [x] `session.info` has `root`, the project root of the current
      document; with no document, that of the working directory.
- [x] `codeless ctl session.list` with three sessions lists each with
      `name`, `socket`, `root` and `current`. A session whose main
      loop is held for two seconds is listed with `name` and `socket`
      only, and the command returns in under a second and a half.
- [x] The documentation (the scripting guide's part on finding a
      session, and "Following an agent" in `docs/configuration.md`)
      names the default, the suffix and `session.rename`, and shows
      telling an agent the viewer's name.

## Execution notes

* **Crates:** codeless-rpc (`lib.rs`: the default name as a pure
  function, binding the first free name, the server's path after a
  rename; `client.rs`: `session.list` asking each session),
  codeless-platform (`ipc.rs`: renaming a bound endpoint under the
  directory lock; the only place with `cfg`), codeless-core
  (`commands/session.rs`: `session.rename`, `root` in `session.info`,
  the `SocketSlot`), codeless (`viewer.rs`, `serve.rs`: the default
  name in place of the process id; the exits that remove the socket
  file), and `codeless_term::lifecycle` if the path it removes on a
  signal is held there.
* **Commands:** adds `session.rename`; changes `session.info` and
  `session.list`.
* **Tests that change:** tests that expect the process id as the
  name of a session started without `--session`
  (`crates/codeless/tests/serve.rs`, `ctl.rs`); the brief names them.
* **Docs:** `docs/scripting-guide.md`, `docs/configuration.md`
  ("Following an agent", "Which session"), `cargo xtask docs`.
* **Depends on:** nothing in this milestone; the orchestrator's
  contract rows (notes, "The pane is chosen per viewer, 2026-12-08").
* **Model:** opus.

## As built

* 2026-12-09, branch session-names (opus), 5 pts, not split.
  `codeless_rpc::default_name` (ASCII letters, digits, `.`, `_`, `-`;
  so `åäö` gives `codeless`: look-alike letters stay out of names an
  agent reads; a question for Andreas whether to allow Unicode
  letters). `codeless_platform::ipc`: `Listener::bind_first` binds the
  first free of `NAME`, `NAME-2` … `NAME-99` under the directory's
  lock, else the process id; an `Endpoint` renames and removes the
  socket file under the lock, only while it is still this session's
  (device and inode). `session.rename` goes through a renamer the
  binary installs (`serve::bind`, shared by the viewer and `serve
  --headless`); the viewer's signal and panic cleanup removes the file
  under its current name. `session.list` asks every session for
  `session.info` at once, 500 ms in all.
* **Review fixes:** a socket is probed with a non-blocking connect
  (`ipc::listening`), so a listener with a full accept queue (a
  suspended viewer) counts as live on Linux and no probe holds the
  lock; on macOS a full queue answers like a dead socket, so such a
  session can still lose its file to a newcomer, without blocking (a
  lock file per socket would fix it: a question for Andreas). A stray
  file at the new path is 1003. `Server::shutdown` removes the file
  when its accepting thread overruns.
* Error kinds as built, in the contract row: 1001
  `session.invalid_name`, 1003 `session.name_taken`, 1004
  `session.no_socket`, 1000 `session.rename_failed`.
* **Deviations:** twenty headless servers stand for "twenty viewers"
  (the same `serve::bind` path); the held main loop is a `foreground`
  user command holding it four seconds, the listing timed in-process
  under 1.5 s; SIGHUP is tested on the viewer only (`serve` listens
  for SIGTERM).
* `cargo xtask ci`, clippy without default features, `cargo xtask red`
  (8 of 8 red), `cargo xtask stress` (10 of 10), by the orchestrator.
  Reviewed by opus (socket security): nothing blocking; a panic hook
  that removes the socket on any thread's panic, older than this
  story, became panic-hook-socket (release 2).
