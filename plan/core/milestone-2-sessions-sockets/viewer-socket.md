# Viewer socket

As a user of the terminal viewer
I want `codeless FILE` to listen on a control socket, as a headless
session does
so that a script, or an agent's tooling, can drive the viewer I am
looking at.

## Refinement

* `docs/decisions.md`, P6 (and D5): `codeless FILE` opens a socket
  unless `--no-socket` is given. The session name is `--session NAME`,
  else the process id (`docs/command-api.md`, Discovery).
* The viewer builds the same pieces as `serve --headless`: the socket
  server and the line sink, with the terminal client as the loop's
  front end in place of the virtual one. Requests from the socket run in the same loop as keys.
* `CODELESS_SOCKET` and `CODELESS_SESSION` are exported to programs
  codeless starts. Nothing starts a program yet: ext 1,
  context-passing, does the export.
* The socket is removed on every exit path the viewer already restores
  the terminal on: `q`, SIGTERM, and a panic.
* If the socket cannot be bound (path too long, directory not
  writable), the viewer still starts and shows a message in the status
  line; a refusal to start would make `less` for agents worse than
  `less`. A session name already in use is the exception: it fails, as
  `socket-server` does.
* Output that is not a terminal (the `render` path) opens no socket.

## Acceptance criteria

- [ ] In the pty harness, `codeless --session v1 FILE` shows the file,
      and `codeless ctl --session v1 doc.open path=other.md` changes
      the screen on the modelled terminal.
- [ ] `codeless ctl --session v1 view.scroll unit=page` scrolls the
      same view the `j` key does.
- [ ] `--no-socket` leaves no socket file and `ctl` exits 3.
- [ ] After `q`, the socket file is gone.
- [ ] An unwritable socket directory leaves a working viewer with a
      message.
- [ ] `codeless FILE | cat` opens no socket.

## Execution notes

* **Crates:** codeless.
* **Commands:** none.
* **Depends on:** socket-server, view-follows-session.
* **Model:** sonnet.
