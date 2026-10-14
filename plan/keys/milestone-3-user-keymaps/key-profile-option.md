# The key profile is an option

As a user who prefers the emacs keys
I want to choose the key profile in the configuration file or on the
command line
so that the viewer starts with my keys, instead of only taking them
after `keys.profile` in a running session.

## Refinement

* Found by Andreas (2026-10-13): `codeless --profile emacs` gave the vi
  keys. `--profile NAME` layers the *configuration* profile
  `profiles/NAME.toml` (core 3, profiles), and the key profile can be
  changed only in a running session with `keys.profile name=emacs`;
  nothing chooses it at start-up or in a file. Decided the same day:
  there is one (P52).
* **Option `keys.profile`**, a string, one of the shipped key profiles
  (`codeless_keymap::PROFILE_NAMES`: `vi`, `emacs`, `less`), default
  `vi` (D9). It is set like any option: in `base.toml`, in a
  configuration profile or in the user file (`keys.profile = "emacs"`,
  or `profile = "emacs"` under `[keys]`), with `--set
  keys.profile=emacs`, and at run time with `config.set`; `config.get`,
  `config.list` and `config.sources` show it. It is in effect from the
  start of the session. `CODELESS` cannot set it: that variable holds
  letter flags without values (`-NS`), as `LESS` does
  (`crates/codeless-config/src/env.rs`), and no value-taking flag is
  added for this.
* **The option is the source of truth; the keymap follows it.**
  `KeysState::new` (`crates/codeless-core/src/commands/keys.rs`) loads
  `DEFAULT_PROFILE`; the option is applied where the user file's
  `[keys.<context>]` tables are applied: at start-up
  (`apply_user_file`) and on `config.reload` (`reload_user_file`, which
  `commands/config.rs` calls with its context), and in the same way
  after `config.set` of any option, swapping the profile layer only
  when the name differs from `Layers::profile_name`. The command
  `keys.profile name=X` sets the option, as `clip.policy policy=` sets
  `clipboard` (`crates/codeless/src/clip_commands.rs`), and the keymap
  follows from there; its result is still `{}`. So the command and the
  option never disagree, and `config.sources` says `runtime` after
  either. A key sequence pending at a swap resolves against the
  bindings it started with, as at a reload.
* **The type.** `codeless-config` depends on `codeless-command` only
  (the dependency table), so the option's type is an enum of the three
  names in `codeless-config`, as `MouseMode` and `ExternalOpen` are,
  and a test in `codeless-core`, which depends on both, holds it equal
  to `PROFILE_NAMES`.
* **An unknown name** is a value outside the option's schema: in a
  file it is reported with the file and the line as any invalid value
  is (a `ConfigIssue`: `config.reload`'s `failures`, `codeless run`'s
  standard error at start) and the layer below stays, so the default
  is in effect; through `config.set` it is -32602
  `config.invalid_value` and nothing changes; `keys.profile name=nano`
  stays -32602 `keys.unknown_profile`.
* **The `[keys.<context>]` layer** applies over whichever profile, as
  now: the `user` layer is untouched by a swap of the profile layer.
* **The loader.** The top-level `keys` table is reserved for the
  contexts and skipped whole (`crates/codeless-config/src/file.rs`,
  `RESERVED_TABLES`). The rule becomes: under `keys`, a sub-table is a
  context and is skipped, a plain value is an option (`keys.profile`)
  and is applied and checked like any other. The guide's sentence
  "`keys` is not an option table" changes with it.
* **`--keys NAME`** (decided here, on the `--mouse` precedent in
  `crates/codeless/src/main.rs`, `MouseWhen::assignment`): short for
  `--set keys.profile=NAME`, winning over it, with clap checking the
  three names. The flag is what a user reaches for, and `--profile` is
  where the confusion came from.
* **Hints.** The help of `--profile` says it layers a configuration
  profile, not a key profile, and points to `--keys`. The issue for a
  `--profile NAME` whose `profiles/NAME.toml` does not exist
  (`config_files.rs`, "profile `NAME` not found") adds, when `NAME` is
  a shipped key profile, "for the key profile use `--keys NAME`". The
  top line of `--help` is unchanged: it would name one option among
  twenty.
* tui 10's active-profile story asks for the profile to be visible
  (`config.get`, the help's first line). It was written as if the
  option `profile` were the key profile; with this story
  `config.get name=keys.profile` answers its first two criteria, and
  the story is adjusted to say so and keeps the help line. Nothing of
  it is done here.
* The guide (`docs/configuration.md`): the option in "Key bindings"
  (the profile first, then the user layer over it), `--keys` in the
  command-line list, and the `profile` paragraph says what it is not.
* Contract: `docs/command-signatures.md`, the `keys.profile` row and
  the decisions table (P52).

## Acceptance criteria

- [x] With no configuration `config.get name=keys.profile` is `"vi"`
      and `keys.effective` origins say `profile:vi`. With a user file
      holding `keys.profile = "emacs"`, `codeless run keys.effective
      context=document` shows `profile:emacs` origins and
      `config.sources` names the file and the line. The same with
      `profile = "emacs"` under `[keys]` beside a `[keys.document]`
      table, whose bindings still apply with origin `user`.
- [x] `--set keys.profile=less` and `--keys less` each start a session
      on the less profile; `--keys` wins over `--set`; `codeless run`
      and the viewer alike.
- [x] `config.set name=keys.profile value=emacs` in a running session
      swaps the profile: `keys.feed` of a key bound in emacs alone runs
      its command, and `config.sources` says `runtime`. `keys.profile
      name=less` makes `config.get` say `less`. `config.reload` with
      the file changed to another profile swaps it; a sequence pending
      at the reload resolves against the old bindings (the test of
      keymap-reload as a model).
- [x] `keys.profile = "nano"` in a file: the failures name the file
      and the line, `config.get` is `"vi"` and the vi keys work.
      `config.set` with `nano`: -32602 `config.invalid_value`, nothing
      changed. `keys.profile name=nano`: -32602 `keys.unknown_profile`.
- [x] `codeless --profile emacs FILE` with no `profiles/emacs.toml`:
      the issue says the profile was not found and points to `--keys
      emacs`; `--profile other` does not. `codeless --help` describes
      `--profile` as a configuration profile and lists `--keys`.
- [x] Stability: `keys.lint`, the tests of keys 1 to 3 and the profile
      tests of `crates/codeless/tests/run.rs` pass untouched.

## Execution notes

* **Crates:** codeless-config (the option and its type, the loader's
  reserved table), codeless-core (`commands/keys.rs`,
  `commands/config.rs`, `config_files.rs` for the hint), codeless
  (`main.rs`: `--keys`); `docs/configuration.md`.
* **Commands:** keys.profile (sets the option); config.set,
  config.reload (the keymap follows them).
* **Depends on:** user-keymap, keymap-reload, core 3 profiles.
* **Model:** sonnet.

## As built

* `--keys` is not `global`, like `--mouse`: it goes before the
  subcommand (`codeless --keys less run ...`, `codeless --keys less FILE`).
  clap lists the three names in its error for another one.
* Criterion 2 is proven for `codeless run` (black box, `--set`, `--keys`,
  `--keys` over `--set` and over the file). The viewer shares the same
  start-up path (`set_set_flags`, one session load); there is no
  pseudo-terminal test of it. The orchestrator checked the viewer in
  `tmux` (2026-10-14): `codeless --keys emacs FILE` pages with `ctrl-v`,
  the vi keys do not; ticked on that and the shared path.
* `codeless-keymap`'s `load_user` now skips a plain value under `keys`
  silently (it used to report "`keys.NAME` must be a table"), because
  the options loader applies and reports it; an unknown plain value is
  reported once, as "no option `keys.NAME`".
* The hint for `--profile NAME` reads "profile `NAME` not found (for the
  key profile use `--keys NAME`)".
* `config.set` became a context command so that the keymap follows it;
  `keys.profile` became one so that it can set the option.
* Tests: `crates/codeless-config/tests/toml.rs` (option, loader),
  `crates/codeless-core/tests/key_profile_option.rs` (commands, reload,
  pending sequence, type equals `PROFILE_NAMES`),
  `crates/codeless/tests/key_profile_flag.rs` (flag, hint, help).
