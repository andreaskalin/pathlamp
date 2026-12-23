# Opening standard input does not take the keys of the viewer

As a reader
I want a command that opens `-` never to swallow my keys
so that I can still quit.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; older for
  `doc.open`; `nav.goto` froze the viewer for good before that story.
* `pathlamp o.txt` in a terminal, then `:doc.open path=-`: the reader
  thread reads the terminal beside the viewer. Of 20 `j`, 12 went into the
  `-` document; quitting took one to five presses of `q`.
* **Decided (P104, Andreas 2026-12-23):** when standard input is a terminal,
  opening `-` in a session with a change poster is an error at once
  ("standard input is a terminal"), and starts no stream.

## Acceptance criteria

- [x] In a viewer whose standard input is the terminal, `doc.open -` and
      `nav.goto -` are an error at once, and every key after them reaches
      the viewer (PTY test).
- [x] `pathlamp -` with a terminal on standard input prints that error and
      ends with status 1, as for a file that cannot be read.
- [x] A viewer with a pipe on standard input is unchanged.

## Execution notes

* **Crates:** pathlamp-core, pathlamp (PTY test); asking whether standard
  input is a terminal needs no `cfg`. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.

## Test writer's notes (2026-12-23)

Tests: `crates/pathlamp/tests/stdin_is_the_terminal.rs`.

* **The error: 1003 `doc.unreadable`**, `data.path` `-`, the message holding
  "standard input is a terminal" (for instance "cannot read stdin: standard
  input is a terminal"). A terminal is a character device, and reading a
  device is refused with that code and kind already (`/dev/null`: "cannot
  read ...: is a device"), for the same reason: the read may not end. A
  failed read of standard input uses it too. Not 1001 `doc.not_open` ("not
  found"; the command asked to open) and not `doc.not_a_file` (what
  `doc.reload` and `bookmark.set` say of `-`, terminal or not). The command
  line has no such error: `render` and the viewer with no FILE give the usage
  error "a FILE is required".
* **`mark.jump` cannot reach `-` here**, and no history step can: a mark or
  an entry in `-` needs `-` to have been open, and `mark.set` of a `-` that
  is not open is 1001. No test.
* **At the `:` prompt** the message shows above the prompt, which stays open
  as after any error; the test closes it with Escape before typing on.
* **Guards** (commit `test:`): pipe and file on a viewer's standard input,
  `serve` with `/dev/null` (a device, but no terminal: it opens as before),
  `run doc.text path=-` reading a terminal to its end.
* **Settled by the orchestrator (2026-12-23):** P104 says opening `-`, so it
  covers `pathlamp -` in a terminal (an error at start; its test was added by
  the orchestrator) and `pathlamp serve` at a terminal, both sessions with a
  change poster. `pathlamp render -`, `pathlamp - | cat` and `pathlamp run`
  read what is typed to its end, as `cat -` does.

**Verified (orchestrator, 2026-12-23):** `xtask red` 2 of 2 (six tests); full
`xtask ci` passed. The acceptance tests are unchanged by the implementer; the
diff was read by the orchestrator. The one check is in `Stream::open`, where a
stream starts. The contract text is in `docs/command-signatures.md`.
