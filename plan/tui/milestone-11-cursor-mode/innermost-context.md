# The innermost key context wins

As someone typing `f` and then a character in the cursor mode
I want the mode to take the `f` and wait for the character
so that a key the document also binds does not fire the document's
command while I am in the mode.

## Refinement

* Found by `cursor-select` and confirmed by Andreas (2026-10-11, P48).
  The keymap resolved by whole sequence over the chain of contexts: in
  `cursor`, `f` was a prefix of the mode's `f <char>` and a complete
  binding of `document` (link hints), so after the 50 ms the
  document's command ran. All four of `f`, `F`, `t`, `T` were lost in
  vi, three in emacs, one in less; and in less `esc` left the mode
  only after the timeout, because `esc v` exists.
* **The rule** (`docs/architecture.md`, Keys): keys typed are looked
  up in the context in effect first; its fallback is asked only for a
  sequence that the nearer context neither binds nor begins. Andreas:
  "innermost always wins".
  * A key that begins a binding of the nearer context waits for the
    rest there, with no timeout to an outer binding.
  * A sequence the nearer context completes runs at once, though an
    outer context has a longer binding that it begins.
  * In one context the existing rule stands: a binding that is also a
    prefix of a longer one in the same context resolves after the
    timeout.
  * A key the nearer context does not know at all falls through, as
    today; so does the second key of a sequence the nearer context
    did not begin.
  * Counts, `<char>` and the layers (`base`, profile, user) are
    untouched.
* `keys.effective` for a context lists what a key does there under
  this rule: an outer binding hidden by a nearer prefix is not listed
  for the inner context. The key sheet follows.
* `keys.lint` reports, as information, an outer binding a shipped
  profile hides this way, so a hidden key is a choice and not an
  accident; the cursor mode's four are expected.
* Shipped profiles are checked for what else the rule changes: every
  context that falls through to `document` (`toc`, `dir`, `results`,
  `select`, `help`, `cursor`) and binds a sequence whose first key
  `document` binds alone. Each such case is listed in "As built" with
  what it now does.

## Acceptance criteria

- [ ] In `cursor`, in the vi, emacs and less profile, `f` then (after
      longer than the timeout) `x` runs the mode's find; the document's
      `f` does not run, whatever the wait. The same for `F`, `t`, `T`.
- [ ] In less, `esc` in the mode leaves it at once.
- [ ] A key the nearer context neither binds nor begins runs the
      outer context's binding as before (`w` in `toc`; `g g` in
      `cursor`).
- [ ] In one context a binding that is a prefix of another still
      resolves after the timeout.
- [ ] `keys.effective context=cursor` lists `f <char>` and no `f`
      alone; `keys.lint` is clean and names the hidden outer bindings
      as information.
- [ ] Property test: for any two layered contexts and any key
      sequence, the command that runs is the nearer context's whenever
      the nearer context binds or begins the sequence typed so far,
      and otherwise what the outer context alone would run.

## Execution notes

* **Crates:** codeless-keymap (`context.rs` lookup, `layers.rs`
  effective, `lint.rs`); tests in codeless-keymap, codeless-core
  (`keys.effective`) and codeless-tui (the cursor mode's keys typed
  apart).
* **Commands:** none new; keys.effective and keys.lint follow the rule.
* **Depends on:** cursor-select.
* **Model:** sonnet.

As built:

* `Keymap::lookup` (`codeless-keymap/src/context.rs`) classifies a
  sequence in the nearest context of the chain that binds or begins its
  first key, and there alone. `Layers::effective` (`layers.rs`), and
  with it the trie `Layers::bindings` builds for the client and
  `keys.effective`, leaves out a sequence of a fallback context whose
  first key a nearer context binds or begins (`hidden_by`). The two
  agree; a property test in each checks them against the same model.
* A sequence begun in a context is resolved there: a begun `g` followed
  by a key the context has no binding for is `Lookup::Unbound`, so the
  resolver does what it did for any prefix followed by a key that
  completes nothing: it clears the sequence and the count, reports
  `Outcome::Reset`, and the key is not fed again (only a pending
  binding-and-prefix re-feeds the key). The outer context is not asked
  about the later keys.
* `keys.lint` (`lint.rs`, `Cx::hidden`) gives an information line for
  each row of a fallback context a nearer context hides, naming the row
  that hides it; `visible`, which the reachability checks use, no longer
  counts a hidden row as a path in the inner context. Errors are
  unchanged.
* The audit of the shipped profiles (every row of `toc`, `dir`,
  `results`, `select`, `help`, `cursor` whose first key `document`
  binds with a longer sequence or the nearer one begins a longer one),
  from the lint's information lines:
  * vi `cursor`: `f`, `F`, `t`, `T` (document: link hints, previous link,
    the table of contents toggle and open) are hidden by the mode's
    `<key> <char>`. Expected.
  * emacs `cursor`: `F`, `t`, `T`. Expected (`f` is not bound by emacs'
    document).
  * less `cursor`: `f` (page forward). `esc u` and `esc v` of the
    document are hidden by the mode's `esc`, which now leaves the mode
    at once. Expected.
  * less `dir`: `esc u` and `esc v` hidden by the pane's `esc` (back to
    the document), which now runs at once. The same family as the mode's
    `esc`.
  * vi `help`: `g g`, `g h` and `g y` of the document are hidden by
    help's `g ?` (back), because `g` now begins a sequence of the help
    context. Not expected: `g g` (top) no longer works in the help in
    vi; reported to the orchestrator, no profile changed.
  * No other context binds a multi-key sequence or a key that begins a
    document sequence.
* Pins updated: `tests/less.rs` (the mode's `esc` and the directory
  pane's `esc` are `Command` and no longer `Both`: they do not wait for
  `esc v`/`esc u`); in `context.rs` the tests `whole_sequences_fall_through_not_single_keys`
  (now: a nearer `g` hides the outer `g g`) and `resolver_uses_the_chain`.
  The sheet and reference are generated from `keys.effective` and no
  pinned output changed.
* `docs/configuration.md` explains the rule under Key bindings, and the
  sentence about `f`/`t` needing the character within 50 ms is gone.
