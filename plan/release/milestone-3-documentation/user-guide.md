# User guide

As a reader
I want a guide that gets me from a built codeless to navigating a
project confidently
so that I do not have to read source code or guess at key bindings to
get started.

## Refinement

Adjusted on 2026-10-31 against the code. The install section is its
own story, [The user guide's install
section](../milestone-4-installing/user-guide-install.md), since it may name only install
methods that exist and those come with release 2. This story writes
everything else, with a short "Getting it" section that says what
exists today: `cargo build --release` and `cargo install --path
crates/codeless`, both already in `README.md`.

* **The file** is `docs/user-guide.md`. `README.md`'s Documentation
  list gets a line for it (and for the scripting and terminal set-up
  guides, once they exist). The guide is for a reader who has never
  used codeless, not for a contributor: architecture and contract
  details stay in `docs/architecture.md` and are not repeated.
* **States first, before any other content**, that codeless is not an
  editor: it never writes to a file it shows (`docs/architecture.md`,
  principle 2). The sentence stands in the first paragraph under the
  title, so a reader coming from `less` or `vim` is not surprised
  later.
* **Covers**, in this order: opening a file, a directory, several
  files and standard input (`codeless FILE`, `codeless DIR`,
  `+LINE`, `+/PATTERN`, `FILE:LINE`, `git log | codeless`; from the
  `FILE` help text in `crates/codeless/src/main.rs`); moving and
  searching in the vi profile; following links and coming back (the
  history: `enter`, `H`, `L`, `tab` between links, `f` for hints);
  marks and bookmarks; the panes (table of contents `t` and `T`,
  directory `-`, history `g h`, focus `w`, `esc` back to the
  document) with the key to open and to close each, since markless's
  pane handling was a known frustration (`docs/research/markless.md`);
  the project search and the finders (`g /`, `g f`, `g t`); the help
  (`f1`, `g ?`, `q` to leave it); the symbol keys (`g d`, `g r`) and
  what the default build answers for the ten tree-sitter languages
  against the scope tier (write this paragraph from
  `docs/configuration.md` as it stands after the release 2 story
  tree-sitter-default is merged; start the story after that merge);
  files that change on disk (live reload, "Files that change" in
  `docs/configuration.md`); copying (`y`, and that the clipboard
  mechanism is chosen for you, with a link to the terminal set-up
  guide); the status line.
* **The two other profiles** (emacs, less) are presented at the level
  a reader needs to pick one: how to switch (`--keys emacs`,
  `keys.profile = "emacs"`) and the three or four keys that differ
  most (`esc /` for `g /` in less, and so on, from the profile files'
  head comments). The full key tables are not reproduced: the guide
  links to the generated key sheet `docs/keys.md` (the story
  [command-reference](command-reference.md); link to it even if that
  story has not merged yet, and say in "As built" if the link was
  blind) and tells the reader that `f1` shows the same sheet inside
  the program.
* **Key tables in the guide carry three columns**: the key, what it
  does, and the command string (`t`, "table of contents", `pane.toggle
  name=toc`). The third column is what makes the tables checkable
  (criterion 2) and it teaches the one idea of the program: every key
  is a command, and the same command works from the prompt (`:`) and
  from a script. Each table is preceded by an HTML comment naming the
  key context it is checked against: `<!-- keys: document -->`,
  `<!-- keys: toc -->`.
* **Editing.** ext milestone 2 (the editor handoff) is not built, so
  the guide does not describe a built-in editor key. It says that
  editing is a handoff to another program and shows the way that
  exists today: a user command in foreground mode
  (`[commands.edit]` with `mode = "foreground"` and
  `$CODELESS_FILE`, `$CODELESS_LINE`; "User commands" in
  `docs/configuration.md`), bound to a key of the reader's choice.
  When ext 2 is built, that section is replaced (orchestrator note in
  the milestone file).
* **Typed examples.** The commands the guide shows as typed input
  (`codeless run doc.outline path=…`, `codeless render …`, `codeless
  run keys.effective …`, whatever the guide uses) are one script,
  `examples/scripts/user-guide.sh` with `user-guide.expected`, run by
  `cargo xtask scripts` in `ci` like the five scripts that exist. The
  guide's fenced blocks that hold typed commands start with the line
  `# examples/scripts/user-guide.sh`; a test (criterion 3) checks
  that every command line of such a block is in the script and every
  output line the guide shows is in the expected file. Examples use
  `fixtures/markdown/*.md`, as the scripts do, and no `jq`
  (CI has none; `sed` and `grep`, as `lib/common.sh` does).
* **A "Words used" section** (Andreas, 2026-10-31): short plain
  definitions, one per term, of the words a reader meets, so a
  non-native speaker never has to guess: command, key context,
  document (and a results document: one line per entry, each a link),
  pane, mark, bookmark, history, hook, user command, job (work that
  runs in the background and reports when done, so the viewer never
  freezes), the watcher (live reload), the status line, profile (a
  key profile against a configuration profile, since
  `docs/configuration.md` warns that `--profile emacs` does not choose
  the emacs keys). Each term is the bold first words of its entry.
  Contributor terms (dispatcher, contract, layer) stay in `docs/`.
* **Links, not copies.** The guide links to `docs/configuration.md`
  for options, to the scripting guide for the command API and to the
  terminal set-up guide for multiplexers; it does not repeat their
  sections (criterion 5).
* **Tests** live in `crates/codeless/tests/user_guide.rs`, reading
  `docs/user-guide.md` from the repository root as `ctl.rs` finds it
  (`CARGO_MANIFEST_DIR/../..`); the binary crate's tests are not
  packaged, so reading outside the crate is fine there. The key check
  runs `codeless run keys.effective context=<ctx>` with an empty
  configuration (see how `run.rs` and `key_profile_flag.rs` isolate
  `CODELESS_CONFIG` and `CODELESS`), vi being the default profile.
* **Out of scope:** the install methods of release 2 (the next
  story), scripting (the scripting guide), terminal and multiplexer
  settings (the terminal set-up guide), the built-in editor handoff
  (ext 2).

## Acceptance criteria

- [x] `docs/user-guide.md` exists, is linked from `README.md`, and
      its "Getting it" section names only `cargo build --release` and
      `cargo install --path crates/codeless` (a test asserts the
      section holds no `cargo install codeless`, no package manager
      name and no download link until the install story adds them).
- [x] Every key the guide names as a default is a vi binding: a test
      parses every table under a `<!-- keys: CONTEXT -->` comment and
      asserts each row's key and command string is a binding
      `keys.effective context=CONTEXT` reports with the vi profile
      and an empty configuration.
- [x] The guide's typed examples are run: `examples/scripts/user-guide.sh`
      passes under `cargo xtask scripts`, and a test asserts that
      every command line of the guide's `# examples/scripts/user-guide.sh`
      blocks is in the script and every output line shown is in
      `user-guide.expected`.
- [x] A test asserts that the first paragraph after the title says
      codeless never writes to a file it shows, before any heading.
- [x] A test asserts that no `##` heading of the guide is also a `##`
      heading of `docs/configuration.md`, `docs/command-api.md`,
      `docs/scripting-guide.md` or `docs/terminal-setup.md` (the two
      guides only if they exist), and that the guide links to all
      four.
- [x] The "Words used" section defines every term listed in the
      refinement (a test checks each term is a bold entry there).

## Execution notes

* **Crates:** codeless (tests only). Files: `docs/user-guide.md`,
  `README.md`, `examples/scripts/user-guide.sh` and `.expected`,
  `crates/codeless/tests/user_guide.rs`.
* **Commands:** none new; the guide uses `run`, `render`,
  `keys.effective`, `doc.outline`, `doc.open`.
* **Depends on:** the release 2 story tree-sitter-default (merged
  first, for the symbols paragraph). Not on the rename: written under
  the current name.
* **Model:** sonnet.
* **Points:** 5 (was 3; the tests, the script and the glossary).
* **Split roles:** no.

## As built

* `docs/user-guide.md`, linked from `README.md`: getting it (only
  `cargo build --release` and `cargo install --path crates/codeless`;
  the heading user-guide-install fills), opening things, moving and
  searching, keys are commands (the `examples/scripts/user-guide.sh`
  blocks), links and coming back, marks and bookmarks, the panes,
  finding things in the project, help, symbols (the ten tree-sitter
  languages, then the scope tier), when a file changes, copying, the
  status line, other key profiles, editing (a `foreground` user
  command until ext 2 lands), and "Words used" (14 terms; "profile"
  separates key profile and configuration profile). The first
  paragraph says codeless never writes a file it shows.
* Every key table has three columns (key, what it does, command) under
  `<!-- keys: CTX -->`, checked against `keys.effective` (vi, empty
  configuration) by `crates/codeless/tests/user_guide.rs` (9 tests).
* Found: the vi and emacs profiles bind no key to marks or bookmarks
  (`mark.set name=a` at the `:` prompt); only the less profile has `m a`
  and `' a`. Not changed: key bindings are Andreas's call.
* The heading test let "Words used" repeat (both guides have one,
  Andreas); fixed by the orchestrator after the scripting guide merged.
* Verified by the orchestrator: `cargo xtask ci` green, red 1 of 1.
