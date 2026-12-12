# Keys fed from a binding or the prompt act as keys pressed one by one

As someone who binds a key or a declared command to `keys.feed`, or
types it at the `:` prompt
I want its keys read as the keys pressed one by one would be
so that a keyboard macro does what typing it does.

## Refinement

* **Found 2026-12-09** by the review of keys-feed-sequence. That story
  made a `keys.feed` that reaches `Session::dispatch` (a script, `codeless
  ctl`, the socket) read each key in the context the key before it
  left: the front end catches up between the keys (`FrontEnd::between_keys`).
  A `keys.feed` dispatched from inside another command's handler
  through `ctx.dispatch` does not pass there: a key bound to
  `keys.feed keys='…'`, a `[commands.x]` declaration, a hook, and the
  `:` prompt (`prompt.accept`, `crates/codeless-tui/src/prompt.rs`
  around line 511). So `:keys.feed keys='v v G $'` still has the bug
  keys-feed-sequence fixed (all keys read in the starting context).
* **Why it was not fixed there:** only a `&mut Registry` exists in a
  handler, and the tui's catch-up needs the `&mut Session` (key
  contexts, state, `nav.update`); about 40 files of `codeless-tui/src`
  take a `Session`. A route suggested by the agent: a registry-level
  hook with the view sync reworked to take the registry, or the split
  moved into `Registry::dispatch`. Decide the route first, in the
  story's plan; a contract change (`docs/architecture.md`) goes to
  the orchestrator.
* **Split roles:** none. **Points:** 3 (it may grow: stop and split
  past 8). **Model:** opus.

## Acceptance criteria

- [x] `:keys.feed keys='v v G $'` at the prompt, in the vi profile on
      a three-line file, selects what the four keys typed select.
- [x] A key bound to `keys.feed keys='v v G $'` does the same.
- [x] keys-feed-sequence's property test still passes; a variant feeds
      the sequence through a binding.

## Execution notes

* **Crates:** codeless-core (`session.rs`, `runtime.rs`, the registry
  in codeless-command), codeless-tui (`front_end.rs`, the catch-up).
* **Depends on:** keys-feed-sequence merged.

## Route

Route (d), chosen 2026-12-12: the client's `between_keys` hook moves
from a `Session` field into a registry state slot. The `keys.feed`
handler lends the registry to a temporary `Session` (a drop guard puts
it back) to settle and run the hook before its first key and after each
key but the last. So every way a `keys.feed` is dispatched gets the same
catch-up: a script, a typed key bound to it, the `:` prompt (whose
`prompt` context is still on the stack when the first key comes), and a
command's or hook's output. No contract changes and the tui stays on the
`Session`. Rejected:
reworking the tui's catch-up to take the registry (8+ points, every tui
module), the split in `Registry::dispatch` (`codeless-command` cannot
read key notation), and deferring the keys until the outer command ends
(changes `keys.feed`'s result and the order of a command output's
lines). Because settle now runs inside a handler, the story is split
roles.

## As built

* The client's hook is a registry state slot, `BetweenKeys` in
  `crates/codeless-core/src/session.rs`; `Session::set_between_keys`
  keeps its signature and fills it.
* `session::between_keys(&mut Registry)` (crate-private) does nothing
  without a hook. With one, it lends the registry to a temporary
  `Session` (`mem::take`), settles the turn and runs the hook, and a
  drop guard (`Lent`) puts the registry back, also on a panic.
* The `keys.feed` handler calls it before each key: before the first
  (at top level too) and so after each key but the last. `follow.key()`
  still runs once per call, and `wait` still applies after the last key
  only. `Session::feed_each`, its case in `Session::dispatch` and
  `split_feed` are gone. The `FrontEnd::between_keys` doc comment says
  the hook now also runs before the first key.
* **AC3, after a test fix:** the bound-key property
  (`a_sequence_fed_by_a_bound_key_does_what_its_keys_fed_one_by_one_do`
  in `crates/codeless-tui/tests/keys_feed_sequence.rs`) fails on
  `vi f1`. The cause is the test, not the feeding: the `f12` binding
  exists only in the `call` viewer, and the key help (`help:keys`)
  lists user bindings, so its screen differs (202 against 205 lines,
  other column widths) once a sequence opens the help. A probe that
  only binds `f12` and feeds `f1` directly shows the same difference.
  A scratch copy of the property that binds `f12` in the `single`
  viewer too passed 256 cases. The orchestrator made that the test
  (split roles: the implementer did not edit it); it passes.
