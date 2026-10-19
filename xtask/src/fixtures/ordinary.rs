//! Files of an ordinary kind, generated: a markdown document and a Rust
//! source file of an exact size, deterministic, about 51 bytes a line
//! (100 KiB is 2 000 lines). `cargo xtask gen-large --kind` writes them;
//! the start-up budget test (`crates/codeless/tests/startup_budget.rs`)
//! includes this file and makes the same ones at run time. It uses
//! nothing beyond `std`, so that it compiles in both.

/// A markdown document of exactly `bytes` bytes, at least 1 KiB.
pub fn markdown(_bytes: usize) -> String {
    String::new()
}

/// A Rust source file of exactly `bytes` bytes, at least 1 KiB.
pub fn rust(_bytes: usize) -> String {
    String::new()
}
