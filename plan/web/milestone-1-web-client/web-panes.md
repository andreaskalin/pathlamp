# Panes

As a reader
I want the table of contents and directory panes available in the
browser
so that I can navigate a project's structure in the web client the way
I do in the terminal.

## Refinement

* Opens and closes side panes through the existing `pane.*` commands
  (`toggle`, `open`, `close`, `focus`, `list`, `resize`) over the
  socket connection; no new command is added, and pane *state* (which
  panes are open, focus) belongs to the web client the same way
  `docs/architecture.md` says view state belongs to any client — the
  browser tab is its own client with its own pane layout, independent
  of whatever the terminal client of the same session has open.
* A pane renders with the same HTML-rendering approach as the main
  document view (classed spans, server-rendered), reusing the
  `html-rendering` story's output rather than a separate rendering
  path for panes.
* Layout in the browser is CSS, not the terminal's row/column layout
  engine — panes size themselves with normal HTML/CSS panel layout,
  consistent with the hard rule that the core never assumes rows and
  columns and each client lays out for its own surface.
* The directory pane supports the same filter and find operations
  (`dir.filter`, `dir.find`) as the terminal, entered through the
  small amount of JavaScript wiring already in place from the
  `web-keys` story, not a separate search implementation.
* Out of scope: resizing panes by mouse drag (a later refinement);
  this story only needs pane open/close/focus to work end to end.

## Acceptance criteria

- [ ] `pane.toggle` for the table-of-contents pane, sent from the
      browser, results in a subsequent render including the TOC
      pane's HTML; toggling again removes it.
- [ ] Opening the directory pane in the web client and filtering it
      with `dir.filter` narrows the rendered file list to matching
      entries.
- [ ] Pane state is independent per client: opening a pane in the web
      client does not open it in a concurrently connected terminal
      client of the same session, and vice versa.
- [ ] `pane.list` from the web client reports only the panes open in
      that client's own view state.
- [ ] A fixture project directory pane renders every entry from
      `fs.list` for that directory, with none dropped.

## Execution notes

* **Crates:** pathlamp-web.
* **Commands:** none (consumes existing `pane.*` and `dir.*`
  commands).
* **Depends on:** html-rendering, web-keys.
* **Model:** sonnet.
