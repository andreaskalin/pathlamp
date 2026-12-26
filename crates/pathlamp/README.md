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

## Install

```bash
cargo install pathlamp
```

Requires Rust 1.90 or newer. Then `pathlamp README.md` or
`pathlamp src/` to read.

**Platforms:** Linux, macOS and Windows. On Windows, use Windows
Terminal. The viewer is new there: it cannot be suspended with `Ctrl-Z`,
and a link to a file is followed in pathlamp, not by the terminal.
What differs there is in the
[terminal guide](https://github.com/andreaskalin/pathlamp/blob/main/docs/terminal-setup.md#windows-terminal).

## The pathlamp-* crates

The `pathlamp-*` crates on crates.io are internal crates of this viewer:
no stable API, they may change in any release. Install `pathlamp`
instead.

## Licence

MIT.

## Repository

https://github.com/andreaskalin/pathlamp
