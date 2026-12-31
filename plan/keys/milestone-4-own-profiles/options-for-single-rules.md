# Options for the rules chosen

As a reader who disagrees with a rule
I want an option that changes it
so that I need no other program for one detail.

## Refinement

* Step B of P135. The rules are those chosen in rules-worth-an-option; about 1 to 2 points each, so the points here are for two or three.
* The default of each option is the behaviour of today. An option holds in every profile, and a profile file can set it, so that a profile
  carries its behaviour with it: how is settled at the adjustment.

## Acceptance criteria

- [ ] Each chosen rule has an option, documented in `docs/configuration.md`, in effect after `config.set` and `config.reload`.
- [ ] With the defaults every test of today passes untouched.
- [ ] A profile file can set these options, and a user's own configuration wins over it.

## Execution notes

* **Crates:** pathlamp-config, pathlamp-tui.
* **Depends on:** own-key-profile, rules-worth-an-option.
* **Model:** sonnet.
* **Points:** 3, an estimate of 2026-12-30, before the adjustment against the code.
