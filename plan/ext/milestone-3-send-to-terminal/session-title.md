# The viewer's name in the terminal title

As a reader with several viewers and agents in one zellij session
I want each viewer to show its session name in the terminal title
so that I can see which viewer is which, and tell an agent the name of
mine without asking pathlamp.

## Refinement

* **Decided by Andreas, 2026-12-08** (P92's follow-up, the notes'
  "The pane is chosen per viewer"): a viewer shows its own name in the
  terminal title, "where it is most natural": zellij shows a pane's
  title in its frame, i3 a window's in its title bar, tmux in its
  status line when configured. `session.info` keeps giving it too.
* **What is shown:** `pathlamp: <session name>`, and the current
  document's file name after it (`pathlamp: review · lib.rs`), so the
  title says both which viewer and what it shows. It follows a
  `session.rename` (session-names) and a change of document at once.
* **Only `pathlamp-term` writes escape sequences** (hard rule): the
  title is a new output of the terminal layer, OSC 2 (`ESC ] 2 ; text
  ST`), written when it changes, never every frame. The text is
  sanitised for it: a session name is already plain (letters, digits,
  `.`, `_`, `-`), but a file name can hold anything, so every control
  character, and any character a terminal could read as the end of the
  sequence, is replaced as `doc.text` replaces control characters, and
  the whole is cut to a bounded length.
* **The reader's own title comes back on exit:** the title is pushed
  on xterm's title stack at start (`CSI 22 ; 2 t`) and popped at exit
  (`CSI 23 ; 2 t`), on every way out the alternate screen is already
  left on (quit, suspend and resume, a panic, a signal). A terminal
  that has no stack keeps pathlamp's last title; that is said in the
  docs.
* **Terminals that cannot:** the capability tiers of the term track
  decide. A terminal without title support (vt100, a dumb terminal, a
  tier that does not claim it) gets no title sequence at all.
* **An option:** `view.title = true` (default on); `false` writes no
  title and touches no stack, for a reader whose multiplexer or window
  manager uses the title for something else.
* **Split roles: yes**, by the sanitising trigger (a file name reaches
  the terminal in a new place): opus writes the tests, the
  orchestrator checks them red, sonnet implements. **Points:** 3.
  **Model:** sonnet (implementation), opus (tests).

## Acceptance criteria

- [ ] With a capable terminal, a session named `review` showing
      `lib.rs` writes the title `pathlamp: review · lib.rs` once; a
      move within the document writes nothing; opening another
      document, and `session.rename name=other`, each write the new
      title once.
- [ ] The title stack is pushed before the first title and popped on
      quit, on suspend (and pushed again on resume), and on the
      panic and signal paths the terminal restore already covers.
- [ ] A file name holding ESC, BEL, a C1 control or ST never reaches
      the terminal raw in the title: the bytes written between `ESC ]
      2 ;` and the terminator hold no control character.
- [ ] A terminal tier without title support, and `view.title = false`,
      write no title and no stack sequence.
- [ ] Property test: for any file name, the bytes of the title
      sequence are one OSC 2 with no control character before its
      terminator, and at most the bounded length.

## Execution notes

* **Crates:** pathlamp-term (the title output and the stack, the
  sanitising), pathlamp-tui (when the title changes), pathlamp-config
  (`view.title`), pathlamp-core only if `session.info` needs nothing
  new (it has the name).
* **Contract:** `docs/architecture.md`, the terminal layer's outputs
  (the title); the orchestrator edits it before dispatch.
* **Depends on:** session-names (the readable default name and
  `session.rename`); not on the send stories.
