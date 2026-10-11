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

- [x] In `cursor`, in the vi, emacs and less profile, `f` then (after
      longer than the timeout) `x` runs the mode's find; the document's
      `f` does not run, whatever the wait. The same for `F`, `t`, `T`.
- [x] In less, `esc` in the mode leaves it at once.
- [x] A key the nearer context neither binds nor begins runs the
      outer context's binding as before (`w` in `toc`; `g g` in
      `cursor`).
- [x] In one context a binding that is a prefix of another still
      resolves after the timeout.
- [x] `keys.effective context=cursor` lists `f <char>` and no `f`
      alone; `keys.lint` is clean and names the hidden outer bindings
      as information.
- [x] Property test: for any two layered contexts and any key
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

* `Keymap::lookup` (`codeless-keymap/src/context.rs`) asks the chain
  at every key: the answer is the first context's, nearest first, that
  does not find the keys typed so far `Unbound`, from that context
  alone. `Layers::effective` (`layers.rs`), and with it the trie
  `Layers::bindings` builds for the client and `keys.effective`, leaves
  out an outer sequence that a nearer context binds or begins, or whose
  proper prefix it completes with no longer binding (`hidden_by`). A
  proper prefix that is also the start of a longer nearer binding does
  not hide it: the keys that follow may still leave the nearer context.
  A property test in each of the two checks them against the same
  model (the layers one skips probes whose proper prefix the nearer
  context completes, since they are never typed).
* A begun sequence followed by a key that nothing completes, in the
  nearer or an outer context, is `Unbound`: the resolver clears the
  sequence and the count, reports `Outcome::Reset`, and does not feed
  the key again (only a pending binding-and-prefix does).
* `keys.lint` (`lint.rs`, `Cx::hidden`) gives an information line for
  each row of a fallback context a nearer context hides, naming the row
  that hides it; `visible`, which the reachability checks use, no longer
  counts a hidden row as a path in the inner context. Errors are
  unchanged.
* The audit of the shipped profiles, from the lint's information lines:
  * vi `cursor`: `f`, `F`, `t`, `T`. emacs `cursor`: `F`, `t`, `T`.
    less `cursor`: `f`, `esc u`, `esc v`. less `dir`: `esc u`, `esc v`.
    All expected; the mode's and the pane's `esc` run at once.
  * vi `help`: `g ?` goes back and `g g`, `g h`, `g y` are the
    document's (the first version of the rule, by the first key, hid
    them; the rule is by the keys typed so far).
  * No other context shows a case.
* Pins updated: `tests/less.rs` (the mode's `esc` and the directory
  pane's `esc` are `Command` and no longer `Both`: they do not wait for
  `esc v`/`esc u`); in `context.rs` the tests `whole_sequences_fall_through_not_single_keys`
  (now `the_nearer_context_that_binds_a_key_keeps_the_sequences_that_start_with_it`:
  a nearer `g` runs at once, in the resolver) and `resolver_uses_the_chain`.
  The sheet and reference are generated from `keys.effective` and no
  pinned output changed.
* `docs/configuration.md` explains the rule under Key bindings, and the
  sentence about `f`/`t` needing the character within 50 ms is gone.
