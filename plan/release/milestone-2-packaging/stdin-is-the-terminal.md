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

- [ ] In a viewer whose standard input is the terminal, `doc.open -` and
      `nav.goto -` are an error at once, and every key after them reaches
      the viewer (PTY test).
- [ ] A viewer with a pipe on standard input is unchanged.

## Execution notes

* **Crates:** pathlamp-core, pathlamp (PTY test); asking whether standard
  input is a terminal needs no `cfg`. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
