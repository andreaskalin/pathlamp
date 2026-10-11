# Selecting with the mouse copies only when asked to

As a reader who marks text while reading
I want a drag to select without touching my clipboard, unless I have
said that selecting should copy
so that what I mark, which may be a secret on the screen, does not
leave the machine or fill a clipboard history by itself.

## Refinement

* Decided by Andreas (2026-10-11), on the orchestrator's
  recommendation. As built by `mouse-selection`, every drag that
  selects overwrites the clipboard on release, and over the remote
  chain the text travels to the local clipboard and whatever records
  it. Copying on release stays possible: it is what he is used to.
* **New option `tui.copy_on_select`**, boolean, **default `false`**.
  As every option it is read from the configuration file (so a choice
  is kept between sessions), `--set`, `config.set` and
  `config.toggle`, and takes effect at once.
* **Off:** releasing the button after a drag leaves the selection
  standing and copies nothing. `y` (the `select` context, `sel.yank
  target=selection`) copies it and ends it, as after a keyboard
  selection; `esc` or a click clears it.
* **On:** releasing copies the selection, by the mechanism `clipboard`
  says, with the message line saying how much, as today.
* **In both cases the selection stays after the release** (Andreas:
  a selection that disappears when the button goes up is not what a
  terminal does). It ends with a click, `esc`, a new drag (which
  replaces it), or `y`. While it stands the key context is `select`.
* No command or parameter is added: with the option on the release
  copies what `sel.yank target=selection` would and keeps the
  selection, inside the client. If that cannot be done without a new
  parameter (a `keep` on `sel.yank`, say), stop and report.
* A refused copy (too large, clipboard off) leaves the selection and
  shows the refusal, as today.
* Out of scope: copying to the primary selection (OSC 52 `p`) so that
  the clipboard is left alone and the middle button pastes; whether a
  copy should be the rendered text; double and triple click
  (`click-select`).

* **As built:**
  * The release is `sel.set` on the range to the release cell. With
    `tui.copy_on_select` on (read with `config.get` at each release,
    so a toggle takes effect at once) it then runs `sel.yank
    target=selection`, which ends the selection, and `sel.set` on the
    range that was selected, so the selection stands. A refused copy
    never reaches the second step. No command or parameter was added.
  * The select key context is observed through `keys.feed keys="esc"`
    (`sel.clear` there).

## Acceptance criteria

- [x] With the default configuration a drag over text selects it,
      and after the release `sel.get` still returns it, nothing has
      reached `clip.copy`, and the key context is `select`.
- [x] After such a drag `keys.feed keys="y"` copies the dragged text
      (one `clip.copy` call) and ends the selection; `esc` instead
      ends it and copies nothing; so does a click.
- [x] With `tui.copy_on_select` true, the release calls `clip.copy`
      once with the dragged text, the message line says how much was
      copied, and `sel.get` still returns the selection.
- [x] `config.toggle name=tui.copy_on_select` in a running session
      changes what the next release does; the option is listed by
      `config.list` with its description and default, and
      `docs/configuration.md` describes it in the mouse section.
- [x] A second drag replaces a standing selection; with the option
      on it copies again.
- [x] Property test: for any sequence of drags, clicks, `y` and `esc`
      with the option off, `clip.copy` is called only by a `y` with a
      selection standing, and with the text `sel.get` returned just
      before it.
- [x] Through the `codeless` binary on a PTY (as
      `crates/codeless/tests/mouse_select.rs`): with the default
      configuration a press, motion and release copy nothing; with
      `--set tui.copy_on_select=true` they copy the dragged text.

## Execution notes

* **Crates:** codeless-config (the option), codeless-tui (`mouse.rs`,
  `selection.rs`), tests in codeless-tui and codeless; the tests of
  `mouse-selection` that expect a copy on release set the option or
  change to the new default, none is weakened.
* **Commands:** none new; option `tui.copy_on_select`.
* **Depends on:** mouse-selection, yank.
* **Model:** sonnet.
