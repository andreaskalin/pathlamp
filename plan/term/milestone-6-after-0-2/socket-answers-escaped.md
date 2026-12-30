# Every line on the socket is escaped

As a program that reads pathlamp's socket and prints what it got
I want every line to be free of characters that move a terminal
so that a viewed file cannot reach my terminal through pathlamp.

## Refinement

* **Found 2026-12-29** by an implementer, by reading; read again by the orchestrator in
  `main` and in v0.2.2, which has it too. Not tried with a real socket yet.
* `docs/command-api.md` promises that all JSON the core writes escapes DEL, the C1
  controls and the bidi controls. `wire::encode` does it, but `pathlamp-rpc` writes some
  lines itself with serde_json, which leaves those characters as they are:
  1. the answer of `job.wait` (`wait.rs`), with the job's result or error;
  2. the event notifications (the forwarder in `lib.rs`), with the event's data;
  3. the answers of `events.subscribe` and `events.unsubscribe` (`lib.rs`), which can
     repeat the client's own `id` and pattern.
  The answer to a line over the limit (`lines.rs`) has only fixed text; it goes the same
  way so that there is one way.
* **Weight: low.** ESC is always escaped by JSON. `pathlamp ctl` encodes again. What is
  left is a program that reads the socket itself and prints the raw line to a terminal
  that obeys C1 controls, or shows text reordered by bidi controls. A program that parses
  the JSON gets the characters either way and has to sanitise what it prints. So no
  release of its own; it is mended in 0.3 and named in the changelog.
* **Where the escaping lives:** `pathlamp-rpc` may not depend on the core
  (`docs/architecture.md`). The escaping of a finished JSON text moves to `pathlamp-text`,
  beside `is_unsafe`; `wire::encode` and `pathlamp-rpc` both call it. `pathlamp-rpc` gets
  `pathlamp-text` as a dependency: the orchestrator changes the crate table with the story.

* **Adjusted 2026-12-30 (orchestrator)**, after large-file-answers-a-script:
  * `crates/pathlamp-rpc/src/opening.rs` writes answers too, with an escape of its own (`ascii`, of every
    character that is not ASCII). It goes, and its answers go through the one function.
  * **The name:** `pathlamp_text::escape_json(json: &str) -> String`, of a finished JSON text: each
    `is_unsafe` character but a line feed or a tab between values becomes `\uXXXX`, one over U+FFFF a
    surrogate pair, as `wire::encode` does it today; its tests move along.
  * **The one place in `pathlamp-rpc`** is the server's writer (`Writer::send`, over the `write_line` that the client shares), through which every line goes, so that a new
    answer cannot forget it. What the loop has encoded already passes unchanged: escaping twice is escaping once
    (a property).
  * Requests that `pathlamp-rpc` sends to its own loop are no lines on the socket and stay as they are; the
    lines a client (`client.rs`) sends too.

## Acceptance criteria

- [x] Over a real socket, a job whose result, and one whose error, holds DEL, U+009B,
      U+202E and U+E0041: the line of `job.wait` has none of them raw, and parses to the
      same value.
- [x] The same for an event's data, and for a subscribe answer that repeats the `id`.
- [x] Property: for any JSON value, the escaped text has no `is_unsafe` character and
      parses to the same value.
- [x] No line is written to the socket that has not gone through the one function.
- [x] `CHANGELOG.md` names it.

## Execution notes

* **Crates:** pathlamp-text, pathlamp-core, pathlamp-rpc. **Split roles** (P129:
  sanitising).
* **Points:** 2. **Model:** sonnet (both).
* After what release 5 has in work in `wait.rs` and `lib.rs` is merged.

**Verified 2026-12-30:** both red commits proven; opus review: no path found by which a viewed file reaches the socket or standard output raw, three wordings mended, one older fault filed as session-name-in-messages; full `ci` green at 326dc1ac, only wording after it.
