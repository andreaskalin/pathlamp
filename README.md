# pathlamp

A read-only terminal viewer and navigator for markdown and source code:
`less` for agentic coding, where the human mostly reads. Rust, single
binary, useful with zero configuration, scriptable from any language
through one command API.

**Made with AI.** Nearly all of pathlamp's code, tests and documentation
were written by AI (Anthropic's Claude), directed by Andreas Kalin, who
decides what it does and how it should behave. Changes are tested
automatically and reviewed mainly by AI, mostly Claude but also others,
such as OpenAI's Codex; not every line has been read by a human.

## Building

Requires Rust 1.92 or newer. Building will use the specific toolchain
version pinned in `rust-toolchain.toml`.

```bash
cargo build --release
```

The binary will be at `target/release/pathlamp`.

The build has tree-sitter by default (the symbols of ten languages read
by a grammar), whose grammars are generated C: building needs a C
compiler (`cc`). `cargo install pathlamp` builds it the same way. To
build without it, and with no C anywhere in the build:

```bash
cargo build --release --no-default-features
```

Symbols are then read by the scope rules alone. That build is also
without the feature `pictures`, and so draws no formulas and shows no
images, but their text: `doc.draw` of a formula answers `unsupported`.
`--features pictures` adds them, still without C.

**Platforms:** Linux, macOS and Windows. On Windows, use Windows
Terminal. The viewer is new there: it cannot be suspended with `Ctrl-Z`,
and a link to a file is followed in pathlamp, not by the terminal.
What differs there is in `docs/terminal-setup.md`.

If you type `pathlamp` often, give it a shorter name in your shell's
start-up file, for example `~/.bashrc`:

```bash
alias lamp=pathlamp
```

## Licence

MIT. See `LICENSE` for details.

## Documentation

- Project plan and design: see `plan/README.md`
- Architecture and crate design: see `docs/architecture.md`
- User guide: see `docs/user-guide.md`
- Configuration: see `docs/configuration.md`
- Terminal set-up (kitty, ssh and et, zellij, tmux, mosh): see
  `docs/terminal-setup.md`
- Scripting (the command API from bash, Python and anything else): see
  `docs/scripting-guide.md`
- [Using pathlamp with Codex and Claude Code](docs/scripting-guide.md#instructions-for-codex-and-claude-code)
