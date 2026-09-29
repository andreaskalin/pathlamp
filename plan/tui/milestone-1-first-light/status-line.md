# Status line

As a reader
I want a status line with the file name, my position and pending
messages
so that I always have my bearings without leaving the document.

## Refinement

* Drawn from `view.info` (position as line and percent) and `doc.info`
  (file path), not recomputed independently — the status line is a
  pure function of results other commands already provide.
* Shows the open file's path, the current line and the percentage
  through the document (matching less's `-m`/`-M` position indicator),
  and pending keys: a partial key sequence, such as a count awaiting a
  motion, or a prefix key awaiting its second key.
* Reserves a message area for the latest message or error. Milestone
  2's `messages` story extends this area with real content; this
  story only reserves and renders the slot, showing nothing when it is
  empty.
* The percentage matches `view.goto target=percent`'s own definition
  of position, so what is read in the status line is exactly what
  `N%` would jump back to.
* Out of scope: message queuing and dismissal timing (the `messages`
  story); this story renders whatever the client's current message
  slot holds, one message at a time.

## Acceptance criteria

- [x] `view.render` on a virtual client with a known fixture and
      cursor position shows the file path and `line/total`, with a
      percentage matching `view.info`'s reported percent.
- [x] `keys.feed keys="2"` shows `2` as pending keys in the status line
      before the motion completes; `keys.feed keys="j"` afterward
      clears the pending indicator.
- [x] The status line renders an empty message area when no message is
      set, and the set text when the message slot holds one.
- [x] Status-line output matches an insta snapshot for a fixed fixture
      and viewport size.

## Execution notes

* **Crates:** codeless-tui.
* **Commands:** none (reads view.info, doc.info).
* **Depends on:** cursor-line, document-view.
* **Model:** sonnet.
