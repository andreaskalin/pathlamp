# Marks have keys in the vi and emacs profiles

As a reader using the default (vi) or the emacs key profile
I want to set a mark and jump back to it with a key
so that I do not have to type `mark.set name=a` at the `:` prompt.

## Refinement

* **Found** by release 3's user-guide story (2026-10-29): only the
  less profile binds marks (`m <char>`, `' <char>`); the vi and emacs
  profiles bind no key to marks or bookmarks.
* **Decided by Andreas, 2026-12-05 (P87):** vi keys are the defaults,
  the emacs profile also gets emacs-like bindings, and everything can
  be customised as before.
* **vi profile** (`crates/codeless-keymap/profiles/vi.toml`, context
  `document`): `m <char>` → `mark.set name={char}`; `' <char>` and
  `` ` <char> `` → `mark.jump name={char}` (vi's two jumps; codeless
  has one, so both keys go to the mark's place).
* **emacs profile** (`emacs.toml`, `document`): the same unmodified
  `m <char>` and `' <char>` as the primary keys (the hard rule: every
  bound command is reachable with unmodified keys), and emacs's
  register keys as aliases: `ctrl-x r space <char>` → `mark.set`,
  `ctrl-x r j <char>` → `mark.jump`. If the keymap cannot express
  `space` inside a sequence before `<char>`, stop and report up.
* **Bookmarks: not in this story.** A bookmark has a name, not a
  character, so a key needs a prompt that asks for the name;
  `prompt.open` cannot open the command prompt with text in it today
  (a contract change). Bookmarks stay at the `:` prompt; a key for
  them is a later question.
* The user guide's key tables (`docs/user-guide.md`, checked against
  `keys.effective` by `crates/codeless/tests/user_guide.rs`) gain the
  marks rows for the vi profile; the sentence saying only the less
  profile has them goes.
* **Split roles:** none. **Points:** 1. **Model:** sonnet.

## Acceptance criteria

- [x] In the vi profile, `keys.feed` of `m a`, a move, then `' a`
      returns the cursor to the marked place, and so does `` ` a ``.
- [x] In the emacs profile, `m a` / `' a` do the same, and so do
      `ctrl-x r space a` / `ctrl-x r j a`.
- [x] The keymap lint passes (no new conflicts, every command still
      reachable unmodified), and the user guide's key tables match
      `keys.effective`.

## Execution notes

* **Files:** `crates/codeless-keymap/profiles/vi.toml`, `emacs.toml`,
  their tests, `docs/user-guide.md`.
* **Depends on:** nothing open.

## As built

* `vi.toml` and `emacs.toml` (`document`) bind `m <char>`, `' <char>`
  (and `` ` <char> `` in vi) and, in emacs, `ctrl-x r space <char>` and
  `ctrl-x r j <char>`. The keymap already expressed `space` inside a
  sequence; no grammar change.
* Tests: `crates/codeless-core/tests/mark_keys.rs` (set, move, jump
  through `keys.feed`, per profile).
* User guide: a marks key table (vi); the backtick is in prose, since
  the guide test's `code()` cannot read a cell holding a backtick.
