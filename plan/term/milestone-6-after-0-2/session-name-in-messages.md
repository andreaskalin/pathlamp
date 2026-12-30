# A session's name cannot move the terminal in a message

As a reader who starts pathlamp with a session name that a script made
I want the messages about it to be plain text
so that the name cannot clear or colour my terminal.

## Refinement

* **Found 2026-12-30** by the review of socket-answers-escaped, by reading; older. Low: the text comes from the caller's own
  arguments or environment, or from `session.rename`, never from a viewed file; default names are cleaned.
* `crates/pathlamp/src/serve.rs` and `viewer.rs` print a socket's error, and the path of the socket, to stderr with
  `eprintln!` and as they are, and a name may hold control characters (`socket_path_in` in `pathlamp-rpc` takes them).
  `pathlamp serve --session $'a\e[31m'`, while that session runs, writes a raw ESC.
* `error_line` in `crates/pathlamp/src/main.rs` sanitises such a line already. Three more `eprintln!` of errors in
  `main.rs` are looked at with it.

## Acceptance criteria

- [x] `serve` and the viewer started with a session name that holds ESC, DEL, U+009B and U+202E: stderr has none of them
      raw, both when the session runs already and in the line that names the socket.
- [x] No message on stderr in `crates/pathlamp` that holds an argument, a path or an error is written unsanitised.

## Execution notes

* **Crates:** pathlamp. **Split roles** (P129: sanitising).
* **Points:** 1. **Model:** sonnet (both).

**Verified 2026-12-30:** the red commit proven (7 tests); full `ci` green at 2298b9ee (14,644 passed), after it only the changelog's wording; merged as e2f73e688. Found with it and mended: a hostile runtime directory and an unknown `--generate` kind were written raw too.
All messages go through `say` in `main.rs`, and clippy refuses a new `eprintln!`. "The socket at … did not stop accepting" (two places) cannot be provoked from outside: checked by reading. The review found nothing raw left but the default panic hook (panic-text-is-plain).
