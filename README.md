# codeless

A read-only terminal viewer and navigator for markdown and source code:
`less` for agentic coding, where the human mostly reads. Rust, single
binary, useful with zero configuration, scriptable from any language
through one command API.

## Building

Requires Rust 1.88 or newer. Building will use the specific toolchain
version pinned in `rust-toolchain.toml`.

```bash
cargo build --release
```

The binary will be at `target/release/codeless`.

## Licence

MIT. See `LICENSE` for details.

## Documentation

- Project plan and design: see `plan/README.md`
- Architecture and crate design: see `docs/architecture.md`
- Configuration: see `docs/configuration.md`
- Terminal set-up (kitty, ssh and et, zellij, tmux, mosh): see
  `docs/terminal-setup.md`
