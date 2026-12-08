# Keys fed together act as keys pressed one by one

As someone who scripts codeless
I want `keys.feed keys='v v G $'` to do what pressing those four keys
does
so that a script and a reader at the keyboard get the same result.

## Refinement

* **Found 2026-12-08** while reproducing a demo finding headless (vi
  profile, a fresh session on a three-line file): `keys.feed keys='v v
  G $'` in one call dispatched `view.column`, `view.column`,
  `view.goto target=line` and nothing for `$`, and no selection
  started (`sel.get` gave `sel.none`). The same four keys fed in four
  calls, and typed in a real client, select the three lines.
* **The likely cause,** to be confirmed by the first test: the keys of
  one call are resolved against the key context the session had at the
  start of the call, so a key that changes the context (the first `v`
  enters cursor mode) does not change how the next keys of the same
  call are read. `keys.feed` (keys 1, feed; `docs/command-signatures.md`)
  promises the keys as if typed.
* **The fix:** each key of a call is resolved against the context the
  previous key left, as the viewer's own keys are.
* **Split roles:** none. **Points:** 2. **Model:** sonnet.

## Acceptance criteria

- [ ] In the vi profile, on a three-line file, `keys.feed keys='v v G
      $'` in one call leaves the same selection as the four keys fed in
      four calls (all three lines), and the `dispatched` list names the
      same commands.
- [ ] Property test: for any short sequence of keys from the shipped
      profiles' bindings, feeding it in one call and feeding it key by
      key give the same `dispatched` commands and the same view state.

## Execution notes

* **Files:** where `keys.feed` resolves its keys (`codeless-keymap`, the
  session's key handling), tests beside keys 1's feed tests.
* **Depends on:** nothing.
