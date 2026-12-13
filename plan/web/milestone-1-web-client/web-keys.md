# Keyboard navigation

As a keyboard user
I want to navigate the web client with the same keys I use in the
terminal
so that I do not have to learn a second set of bindings for the
browser.

## Refinement

* Reads the effective key map through the existing `keys.effective`
  command over the socket connection — this story does not build a
  second keymap for the browser; it consumes the one the terminal
  already uses.
* Browser key handling is deliberately conservative: since a browser
  "steals Ctrl-W, Ctrl-T and Ctrl-N," only unmodified-key bindings are
  wired up by default. This matches the project-wide hard rule that
  every shipped-profile command is already reachable with unmodified
  keys, so no browser-specific fallback bindings are needed.
* A keydown event in the document view is translated to a command
  string using the same key-notation parser the terminal and
  `pathlamp ctl` use, sent over the WebSocket as a request; the result
  updates the rendered view in place, not a full page reload.
* Key events inside a text input (the command prompt, a search box)
  are not intercepted as navigation keys — normal browser text-editing
  applies, mirroring how the terminal's `prompt` context suppresses
  `document`-context bindings.
* Out of scope: mouse-driven link hints and pane toggling by key —
  link hints already work as `<a>` elements from the `html-rendering`
  story; pane-specific keys are the `web-panes` story.

## Acceptance criteria

- [ ] Loading the web client and sending the key for `nav.back` (as
      reported by `keys.effective` for the `document` context) moves
      the view to the previous location, observed in the rendered
      response.
- [ ] A keydown inside the command-prompt input does not trigger
      document-context navigation, even for a key that is bound to a
      navigation command outside the prompt.
- [ ] Changing the effective key map (`keys.bind`) on the session and
      reloading the web client changes which browser key triggers
      `nav.back`, proving the browser has no hard-coded bindings of
      its own.
- [ ] A Ctrl-chord the research lists as browser-reserved (for
      example `Ctrl-W`) is not relied on by any default web-client
      binding — a test asserts every default binding reachable in the
      web client is also reachable with an unmodified key.
- [ ] `pathlamp ctl keys.feed` and the equivalent browser key press
      produce the same resulting navigation state for a fixture key
      sequence, proving both paths reach the same commands.

## Execution notes

* **Crates:** pathlamp-web, pathlamp-keymap.
* **Commands:** none (consumes `keys.effective` and issues existing
  view/nav commands).
* **Depends on:** html-rendering.
* **Model:** sonnet.
