# Base layer

As a keyboard user
I want a small set of always-safe bindings loaded before any profile
so that codeless is navigable the moment it starts, with zero
configuration and no profile chosen.

## Refinement

* The `base` layer loads for every session regardless of the chosen
  profile. It binds only the safe core from `docs/architecture.md`'s
  Keys section: arrows, pgup/pgdn, home/end, `q`, `esc`, `f1` — no
  letters, no digits, no punctuation.
* Context `document` (falling through to the others per the
  `contexts` story): `down`/`up` → `view.scroll unit=line`/
  `view.scroll unit=line count=-1`; `pgdn`/`pgup` →
  `view.scroll unit=page`/`view.scroll unit=page count=-1`;
  `home`/`end` → `view.goto target=top`/`view.goto target=bottom`;
  `left`/`right` → `nav.back`/`nav.forward`; `q` → `session.close`;
  `f1` → `keys.effective` (a plain listing, until milestone 3's cheat
  sheet exists).
* `esc` is deliberately left unbound to any command here: it is
  consumed by the `sequences` story's pending-sequence canceller
  before layer resolution runs, so binding it to a command at this
  layer would never fire.
* No binding in this layer uses a Ctrl or Alt chord — there is nothing
  to make an unmodified alternative for, since everything here already
  is one.
* This layer is what `vi-profile`, `emacs-profile` and `less-profile`
  all inherit; none of them repeat these bindings.

## Acceptance criteria

- [ ] With no profile selected, `codeless run keys.effective
      context=document` lists `down`, `up`, `pgdn`, `pgup`, `home`,
      `end`, `left`, `right`, `q` and `f1`, all with `origin="base"`.
- [ ] `codeless run keys.feed keys="down"` dispatches
      `view.scroll unit=line`.
- [ ] `codeless run keys.feed keys="q"` dispatches `session.close`.
- [ ] `codeless run keys.lint` reports zero errors against the base
      layer alone.
- [ ] No binding in the base layer's data file uses `ctrl-` or `alt-`.

## Execution notes

* **Crates:** codeless-config (profile loading); `profiles/base.toml`
  (data file, not a crate).
* **Commands:** none new — binds the existing view.scroll, view.goto,
  nav.back, nav.forward, session.close and keys.effective.
* **Depends on:** keys/milestone-1.
* **Model:** haiku.
