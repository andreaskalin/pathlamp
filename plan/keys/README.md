# Keys track

This track owns `pathlamp-keymap`, the pure library that turns key
events into command strings, and the shipped profile data files under
`profiles/`. It does not own a terminal: the crate never reads a byte
from a tty, and every behaviour it adds is provable with
`pathlamp run` before a single key press is wired to it.

The track builds in three steps. Milestone 1 is the model: notation,
sequences with counts, contexts and layered resolution, all pure and
testable without a terminal. Milestone 2 is the content: three shipped
profiles (vi, emacs, less) that are usable with zero configuration, and
a lint that keeps them honest about working inside a multiplexer.
Milestone 3 is the user's own layer: bindings from the config file,
reloadable without restarting, and a generated cheat sheet so
documentation never drifts from what is actually bound.

The track exists on its own because keys are consumed everywhere —
every other track that adds a command also adds its default bindings
here, in the same change, per `docs/execution-guide.md`'s "profiles are
data" rule. Keeping the model and the shipped data in one track means
that rule has one clear owner. Milestone 1 runs in phase 1, right after
`pathlamp-core`'s own milestone 1, because the `tui` track's key
handling depends on this model existing first. Milestones 2 and 3
follow in phases 2 and 3 as later tracks add the commands whose
bindings they need.

Design stances:

* **Bindings hold command strings.** A binding is `(sequence, context)
  → command string`, the exact syntax `pathlamp ctl` accepts
  (`docs/command-api.md`). There is nothing a key can do that a script
  cannot do first, which is what makes every key binding testable
  through `keys.feed` before it has a widget.
* **Safe keys first.** The safe core — unmodified printable keys,
  arrows, pgup/pgdn, home/end, enter, esc, tab, space, backspace — is
  the only thing every terminal in the support matrix agrees on
  (`docs/research/terminal-compatibility.md` section 0, "Safe core").
  Ctrl and Alt chords are convenience aliases, never the only way to
  reach a command; the kitty keyboard protocol, which would make more
  chords reliable, ships off by default, so the keymap has to work
  without it from day one.
* **Ambiguous keys are the same key.** `ctrl-i` and `tab`, `ctrl-m` and
  `enter`, and `ctrl-[` and `esc` are indistinguishable bytes in legacy
  terminal mode (`docs/research/terminal-compatibility.md` section 0,
  "Keys to avoid or double-bind"). Treating them as anything but one
  canonical key would let a profile silently define two different
  behaviours for input that arrives identically.
* **Layers, later wins.** `base` → profile → user, resolved per
  context, with an explicit unbind value. This is the layering scheme
  recommended in `docs/research/web-and-navigator-ux.md` section B4
  after surveying yazi, Helix and VS Code's approaches; it lets a
  profile change one key without restating the rest, and lets
  `keys.effective` show, for any binding, which layer put it there.
* **Profiles are data files**, not code. A story elsewhere that adds a
  command adds its default bindings to the shipped profiles in the
  same change (`docs/execution-guide.md`), so the profiles never drift
  behind the command catalogue the way a hand-maintained cheat sheet
  would.
* **A lint guards the defaults.** Andreas's own recurring failure —
  the emacs undo chord not arriving inside zellij — traces to exactly
  the kind of chord this track must never ship as a command's only
  path (`docs/research/terminal-compatibility.md` section 0, "The undo
  key case"). A lint that runs in CI, not a habit of remembering the
  avoid-list by hand, is what keeps that from recurring with the next
  chord nobody thought to check.

## Milestones

* [x] **Milestone 1 — Key model** ([milestone-1-key-model.md](milestone-1-key-model.md)) — 20 pts
  Keys, sequences, counts, contexts and layered resolution as a pure
  library, with the runtime commands (`keys.effective`, `keys.bind`,
  `keys.unbind`, `keys.profile`, `keys.feed`) that expose it.
  Demo: print the effective document-context keymap with origins,
  through `pathlamp run keys.effective`.
* [x] **Milestone 2 — Profiles** ([milestone-2-profiles.md](milestone-2-profiles.md)) — 26 pts
  Three shipped profiles — vi, emacs, less — plus `keys.lint`, which
  fails the build if a shipped profile leaves a command without an
  unmodified-key path or depends on an unreliable chord as its only
  binding.
  Demo: `pathlamp --profile emacs README.md` inside zellij, in its
  default mode, with every navigation command reachable.
* [x] **Milestone 3 — User keymaps** ([milestone-3-user-keymaps.md](milestone-3-user-keymaps.md)) — 11 pts
  The user's own bindings, stacked on a profile, reloadable without
  restarting, plus a cheat sheet generated from the effective map;
  and the profile itself as an option (2026-10-13).
  Demo: add a binding to the config file, run `pathlamp ctl
  config.reload`, press the key.

* [ ] **Milestone 4 — Own profiles** ([milestone-4-own-profiles.md](milestone-4-own-profiles.md)) — 22 pts
  A study first (P145); then a key profile file of the user's own, options for the rules that are
  a matter of taste, and several commands on one key (P135; 0.6).
  Demo: `pathlamp --keys mine README.md`.
* [ ] **Milestone 5 — Behaviour as data** ([milestone-5-behaviour-as-data.md](milestone-5-behaviour-as-data.md)) — 24 pts
  All that the shipped profiles do is in their files. Last in 0.6, and
  cut if the study in milestone 4 says that it is too hard.
  Demo: change what ends a selection in a profile file.

Total: 103 pts across 5 milestones.
