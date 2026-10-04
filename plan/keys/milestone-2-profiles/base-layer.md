# Base layer

As a keyboard user
I want a small set of always-safe bindings loaded before any profile
so that codeless is navigable the moment it starts, with zero
configuration and no profile chosen.

## Refinement

* The `base` layer (`profiles/base.toml`, from the `profile-loader`
  story) loads for every session regardless of the chosen profile. It
  binds only the safe core from `docs/architecture.md`'s Keys section:
  arrows, pgup/pgdn, home/end, `q`, `f1` — no Ctrl or Alt chords, and
  no other letters, digits or punctuation.
* Context `document` (falling through to the others per the
  `contexts` story): `down`/`up` → `view.scroll unit=line`/
  `view.scroll unit=line count=-1`; `pgdn`/`pgup` →
  `view.scroll unit=page`/`view.scroll unit=page count=-1`;
  `home`/`end` → `view.goto target=top`/`view.goto target=bottom`;
  `left`/`right` → `nav.back`/`nav.forward`; `q` → `session.close`;
  `f1` → `pane.toggle name=help`. Base owns `f1`: the three profiles
  do not repeat it, so its origin is `base` whatever the profile.
* Today's code also binds `dir` context `enter`/`backspace`
  (`dir.enter`/`dir.up`); nav 3 owns those bindings and adds them to
  this file in the change that adds the commands. Until then they are
  not in base.
* `esc` is left unbound in base. With nothing pending the resolver
  looks `esc` up like any key, so binding it would work; but the only
  command it would take is `search.clear` (search 1, phase 3), and the
  `less` profile uses `esc` as the prefix of `esc u`. A pending
  sequence is cancelled by `esc` before any lookup (the `sequences`
  story); that behaviour is unchanged.
* **Counts (decision P8).** A typed count is dropped when the bound
  command's parameters have no `count`: `5 q` quits. Today
  `apply_count` in `crates/codeless-core/src/commands/keys.rs` puts
  `count` into every resolved command and the dispatcher rejects it as
  an unknown parameter, which is the known wrinkle "after a typed
  count, `q` does not quit until `esc`". The fix is in `keys.feed` /
  the shared key path (the tui uses the same one), by looking at the
  target command's parameter schema. Bindings that already carry a
  `count` and `view.goto`'s `value` rule are unchanged.
* No binding in this layer uses a Ctrl or Alt chord — there is nothing
  to make an unmodified alternative for, since everything here already
  is one.
* This layer is what `vi-profile`, `emacs-profile` and `less-profile`
  all inherit; none of them repeat these bindings.
* The home/end/pgup/pgdn keys are missing on some laptop keypads.
  Base is therefore never the only path to a navigation command: each
  profile gives top, bottom and page movement a letter or punctuation
  key too, and the lint checks it (`keymap-lint`).

## Acceptance criteria

- [x] With the default profile (`vi`) active, `codeless run
      keys.effective context=document` lists `down`, `up`, `pgdn`,
      `pgup`, `home`, `end`, `left`, `right`, `q` and `f1`, all with
      `origin="base"`; the same holds after `keys.profile name=emacs`
      and `name=less`.
- [x] `codeless run keys.feed keys="down"` dispatches
      `view.scroll unit=line`.
- [x] `codeless run keys.feed keys="q"` dispatches `session.close`.
- [x] `keys.feed keys="5 q"` dispatches `session.close` with no
      `count` parameter and closes the session; `keys.feed keys="5 j"`
      still dispatches `view.scroll unit=line count=5`.
- [x] Property test: for every command bound in the shipped profiles
      and any typed count 1..=MAX_COUNT, `keys.feed` never returns an
      unknown-parameter error caused by the count; a command without a
      `count` parameter receives none.
- [x] A PTY or virtual-client test: type `5`, then `q`; the viewer
      exits without an `esc` in between.
- [x] `codeless run keys.lint` reports zero errors against the base
      layer alone (once `keymap-lint` exists; until then the
      "no `ctrl-`/`alt-`" check below stands in).
- [x] No binding in the base layer's data file uses `ctrl-` or `alt-`.

## Execution notes

* **Crates:** codeless-keymap (`profiles/base.toml`, data file, not a
  crate), codeless-core (the count fix in `commands/keys.rs`).
* **Commands:** none new — binds the existing view.scroll, view.goto,
  nav.back, nav.forward, session.close and pane.toggle.
* **Depends on:** profile-loader, keys/milestone-1.
* **Model:** sonnet (the count fix touches the shared key path).
