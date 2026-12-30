# A panic outside the viewer is written as plain text

As a reader who runs `pathlamp serve`, `run`, `render`, `ctl` or `caps`
I want the text of a panic to be cleaned as in the viewer
so that a fault in pathlamp cannot let a file move my terminal.

## Refinement

* **Found 2026-12-30** by the review of session-name-in-messages, by reading; older. Low, a second line of defence: it takes a panic whose text holds text of a file or an argument, and none is known.
* The hook that sanitises is installed only with the terminal (`install_panic_hook` in `crates/pathlamp-term/src/lifecycle.rs`); `main` wraps Rust's own hook elsewhere, which writes the text raw.
* **Settled:** the same sanitised lines in every mode; what the viewer does with the screen stays as it is.

## Acceptance criteria

- [ ] A forced panic whose text holds ESC, DEL, U+009B and U+202E, in `serve`, `run`, `render` and `ctl`: stderr has none of them raw, still names the place in the source, and the exit code is as before.
- [ ] A panic that a job catches is told as before.

## Execution notes

* **Crates:** pathlamp, pathlamp-term. **Split roles** (P129: sanitising).
* **Points:** 1. **Model:** sonnet (both).
