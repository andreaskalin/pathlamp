# A key that clears the search highlight

As a vi or emacs user
I want one key that removes the search highlight
so that I do not have to type `:search.clear` when I am done with a
search.

## Refinement

* Found on the tui 4 demo (2026-10-10): Andreas tried `:noh`.
  `search.clear` exists, and only the less profile binds it
  (`esc u`).
* **Decided by Andreas (2026-10-10):** `esc` in the `document` context of the vi and emacs
  profiles. It is unbound there today, and it is the key people
  press to "get out". A typed count is still cancelled by `esc`
  first; with no count pending it clears the highlight.
* In emacs, `esc` is also the first byte of the `alt-` keys; a lone
  `esc` resolves after the decoder's 100 ms, as everywhere else.
* No `:noh` alias: commands have one name.

## Acceptance criteria

- [x] In the vi and the emacs profile, after a search is accepted,
      `keys.feed keys="esc"` leaves `search.matches` empty and no
      match highlighted in `view.render`.
- [x] With a count typed, the first `esc` cancels the count and the
      highlight stays; the second clears it.
- [x] `esc` with no search active does nothing and reports no error.
- [x] `keys.lint` is clean; the help lists the binding.

## Execution notes

* **Crates:** codeless-keymap (profile data); codeless-tui only if
  the count rule needs it.
* **Commands:** search.clear (bound, unchanged).
* **Depends on:** tui/milestone-4 search-ui.
* **Model:** haiku.
