# Layers

As a script author
I want to inspect and change the effective keymap at runtime, with a
visible origin for every binding
so that I can debug why a key does what it does and script new
bindings without editing a profile file.

## Refinement

* Three ordered layers per context: `base`, `profile` (vi, emacs or
  less), `user`; later layers override earlier ones key by key, not
  layer by layer — a profile only needs to state where it actually
  differs from `base`.
* An explicit unbind value: a layer can bind a key to `unbind`, which
  removes any lower layer's binding for that key in that context with
  no replacement, rather than requiring the layer to know what it is
  removing.
* `keys.effective context=<ctx>` returns the resolved bindings for a
  context: each entry's key notation, command string and **origin**
  (`base`, `profile:vi`, `user`), which is what the milestone's demo
  pipes through `jq`.
* `keys.bind context=<ctx> keys=<notation> command=<string>` and
  `keys.unbind context=<ctx> keys=<notation>` mutate the `user` layer
  only, at runtime; `base` and the active profile layer are immutable
  once loaded, matching "layers, later wins" from the track's design
  stances.
* `keys.profile name=<vi|emacs|less>` swaps the active profile layer
  for every context at once. It is a session-level operation (lives in
  `codeless-core`, not the pure `codeless-keymap` crate) and is tested
  at the command level.
* Canonicalisation (`notation`) and fall-through (`contexts`) both
  apply before layer resolution: the origin reported reflects where
  the canonical key actually got its binding, not the spelling the
  caller typed.
* Out of scope: loading a profile's content from the shipped data
  files (milestone 2) or a user's config file (milestone 3). This
  story wires the three-layer mechanism and accepts profile/user data
  handed to it in memory.

## Acceptance criteria

- [x] `keys.effective context=document` lists a binding present only
      in `base` with `origin="base"`.
- [x] After `keys.bind` adds a binding in `user`, `keys.effective`
      shows it with `origin="user"`, overriding an identically-keyed
      `base` binding.
- [x] `keys.unbind` on a key that exists only in `base` makes it
      absent from the effective map, not merely reset to `base`.
- [x] `codeless run keys.profile name=emacs` followed by
      `codeless run keys.effective context=document` reflects the
      emacs profile's bindings, exercised through `codeless run`.
- [x] `keys.bind` with malformed key notation returns error code
      -32602 (invalid parameters) and leaves the layer unchanged.
- [x] Property test: binding then immediately unbinding the same key
      in `user` returns the effective map to its pre-bind state.

## Execution notes

* **Crates:** codeless-keymap, codeless-command, codeless-core.
* **Commands:** keys.effective, keys.bind, keys.unbind, keys.profile.
* **Depends on:** notation, sequences, contexts.
* **Model:** sonnet.
