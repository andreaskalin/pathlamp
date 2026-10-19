//! Fixture corpus support: the `gen-large` generator and the corpus tests.

mod ordinary;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Generate a large text file with specified byte count.
///
/// The output is deterministic and valid UTF-8, containing a mix of ASCII prose,
/// wide characters, and long lines. If the target byte count falls mid-character,
/// it is padded with ASCII to reach exactly that size.
pub fn large_text(bytes: usize) -> String {
    if bytes == 0 {
        return String::new();
    }

    // Mix of content: ASCII prose, some CJK, some wide emoji
    let mixed_content = [
        "The quick brown fox jumps over the lazy dog.\n",
        "Hello, 世界! こんにちは! 안녕하세요!\n",
        "🎉 🎊 🌟 ✨ 💫\n",
        "Lorem ipsum dolor sit amet, consectetur adipiscing elit.\n",
    ];

    let mut result = String::new();
    let mut cycle = 0;

    while result.len() < bytes {
        let line = mixed_content[cycle % mixed_content.len()];
        result.push_str(line);
        cycle += 1;

        // If we've exceeded the target, trim back to exactly the right byte count
        if result.len() > bytes {
            // Trim character by character from the end to ensure valid UTF-8
            while result.len() > bytes {
                result.pop();
            }
            break;
        }
    }

    // If still under the target, pad with ASCII to reach exactly the byte count
    while result.len() < bytes {
        result.push('x');
    }

    result
}

/// What `gen-large` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Mixed text: prose, wide characters, emoji ([`large_text`]).
    Text,
    /// A markdown document: headings of three depths, paragraphs,
    /// lists and fenced Rust blocks.
    Markdown,
    /// Rust source: functions, comments and strings.
    Rust,
}

impl Kind {
    /// The text of this kind, exactly `bytes` long.
    pub fn generate(self, bytes: usize) -> String {
        match self {
            Kind::Text => large_text(bytes),
            Kind::Markdown => ordinary::markdown(bytes),
            Kind::Rust => ordinary::rust(bytes),
        }
    }
}

/// Writes `kind`'s text of exactly `bytes` bytes to `path`.
pub fn write_generated(path: &Path, kind: Kind, bytes: usize) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, kind.generate(bytes))
}

const GEN_LARGE_USAGE: &str =
    "usage: xtask gen-large --bytes <N> [--kind <text|markdown|rust>] [--out <path>]";

/// What `gen-large` was asked for.
#[derive(Debug, PartialEq, Eq)]
struct GenLarge {
    bytes: usize,
    kind: Kind,
    out: Option<PathBuf>,
}

/// Parses `--bytes <N> [--kind <kind>] [--out <path>]`; `--bytes` is
/// required, the kind is `text` unless given, and the markdown and Rust
/// kinds need at least 1 KiB.
fn parse_gen_large(mut args: impl Iterator<Item = String>) -> Result<GenLarge, String> {
    let mut bytes = None;
    let mut kind = Kind::Text;
    let mut out = None;
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--bytes" => {
                bytes = Some(
                    value
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --bytes value `{value}`"))?,
                );
            }
            "--kind" => {
                kind = match value.as_str() {
                    "text" => Kind::Text,
                    "markdown" => Kind::Markdown,
                    "rust" => Kind::Rust,
                    _ => return Err(format!("invalid --kind value `{value}`")),
                };
            }
            "--out" => out = Some(PathBuf::from(value)),
            _ => return Err(format!("unknown option `{flag}`")),
        }
    }
    let bytes = bytes.ok_or("--bytes is required")?;
    if kind != Kind::Text && bytes < ordinary::MIN_BYTES {
        return Err(format!(
            "a generated {value} file has at least {min} bytes",
            value = if kind == Kind::Rust {
                "Rust"
            } else {
                "markdown"
            },
            min = ordinary::MIN_BYTES
        ));
    }
    Ok(GenLarge { bytes, kind, out })
}

/// Entry point of `cargo xtask gen-large`. Not part of `ci`.
pub fn run_gen_large(args: impl Iterator<Item = String>) -> ExitCode {
    let GenLarge { bytes, kind, out } = match parse_gen_large(args) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("xtask: {message}\n{GEN_LARGE_USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let out = out.unwrap_or_else(|| repo_root().join("target/fixtures/large.txt"));
    match write_generated(&out, kind, bytes) {
        Ok(()) => {
            println!("xtask: wrote {bytes} bytes to {}", out.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("xtask: cannot write {}: {error}", out.display());
            ExitCode::FAILURE
        }
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the repository")
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn fixtures_dir() -> PathBuf {
        repo_root().join("fixtures")
    }

    fn fixture(relative: &str) -> Vec<u8> {
        let path = fixtures_dir().join(relative);
        fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    fn walk(dir: &Path, base: &Path, found: &mut Vec<String>) {
        for entry in fs::read_dir(dir).expect("cannot read fixtures directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                walk(&path, base, found);
            } else {
                let relative = path.strip_prefix(base).expect("under fixtures/");
                let parts: Vec<_> = relative.iter().map(|p| p.to_string_lossy()).collect();
                found.push(parts.join("/"));
            }
        }
    }

    /// Manifest rows as (path, category) pairs.
    fn manifest_rows() -> Vec<(String, String)> {
        let text = String::from_utf8(fixture("MANIFEST.md")).expect("manifest is UTF-8");
        text.lines()
            .filter(|line| line.starts_with('|'))
            .map(|line| {
                line.trim_matches('|')
                    .split('|')
                    .map(|cell| cell.trim().to_string())
                    .collect::<Vec<_>>()
            })
            .filter(|cells| cells.len() >= 5)
            .filter(|cells| cells[0] != "Path" && !cells[0].starts_with('-'))
            .map(|cells| (cells[0].clone(), cells[1].clone()))
            .collect()
    }

    #[test]
    fn manifest_lists_exactly_the_files_under_fixtures() {
        let mut files = Vec::new();
        walk(&fixtures_dir(), &fixtures_dir(), &mut files);
        files.retain(|f| f != "MANIFEST.md");
        assert!(!files.is_empty(), "no fixture files found");
        let mut listed: Vec<String> = manifest_rows().into_iter().map(|(p, _)| p).collect();
        files.sort();
        listed.sort();
        assert_eq!(
            files, listed,
            "files under fixtures/ and manifest rows differ"
        );
    }

    #[test]
    fn manifest_covers_every_required_category() {
        let categories: Vec<String> = manifest_rows().into_iter().map(|(_, c)| c).collect();
        for required in [
            "nested lists",
            "wide tables",
            "long words",
            "emoji",
            "CJK",
            "combining characters",
            "CRLF",
            "invalid UTF-8",
            "hostile escape/bidi",
        ] {
            assert!(
                categories.iter().any(|c| c == required),
                "no manifest row has category `{required}`"
            );
        }
    }

    #[test]
    fn real_markdown_samples_are_copies_of_the_root_files() {
        for name in ["prompt.md", "idea-review.md"] {
            let copy = fixture(&format!("markdown/{name}"));
            assert!(!copy.is_empty(), "{name} fixture is empty");
            let original = fs::read(repo_root().join(name)).expect("root file exists");
            assert_eq!(copy, original, "{name} fixture drifted from the root file");
        }
    }

    #[test]
    fn fixtures_are_not_executable_in_the_git_index() {
        let output = Command::new("git")
            .args(["ls-files", "-s", "--", "fixtures"])
            .current_dir(repo_root())
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git ls-files failed");
        let listing = String::from_utf8(output.stdout).expect("git output is UTF-8");
        assert!(listing.lines().count() > 0, "no fixtures in the git index");
        for line in listing.lines() {
            assert!(line.starts_with("100644 "), "not a plain file mode: {line}");
        }
    }

    #[test]
    fn crlf_files_keep_their_carriage_returns() {
        for name in ["text/crlf.txt", "text/mixed-line-endings.txt"] {
            assert!(contains(&fixture(name), b"\r\n"), "{name} lost its CRLF");
        }
    }

    #[test]
    fn mixed_line_endings_has_lf_crlf_lone_cr_and_no_final_newline() {
        let bytes = fixture("text/mixed-line-endings.txt");
        assert!(contains(&bytes, b"\r\n"));
        assert!(bytes.windows(2).any(|w| w[1] == b'\n' && w[0] != b'\r'));
        assert!(bytes.windows(2).any(|w| w[0] == b'\r' && w[1] != b'\n'));
        assert!(!bytes.ends_with(b"\n") && !bytes.ends_with(b"\r"));
    }

    #[test]
    fn invalid_utf8_file_is_invalid_and_has_each_case() {
        let bytes = fixture("hostile/invalid-utf8.txt");
        assert!(std::str::from_utf8(&bytes).is_err());
        let cases: [(&str, &[u8]); 9] = [
            ("lone continuation", b"\x80"),
            ("overlong 2-byte", b"\xC0\xAF"),
            ("overlong 3-byte", b"\xE0\x80\xAF"),
            ("truncated before ASCII", b"\xE2\x82 "),
            ("0xFF", b"\xFF"),
            ("0xFE", b"\xFE"),
            ("surrogate", b"\xED\xA0\x80"),
            ("above U+10FFFF", b"\xF4\x90\x80\x80"),
            ("valid text between", b"valid text"),
        ];
        for (name, needle) in cases {
            assert!(contains(&bytes, needle), "missing case: {name}");
        }
        assert!(bytes.ends_with(b"\xE2\x82"), "no truncated sequence at EOF");
    }

    #[test]
    fn hostile_file_carries_each_attack() {
        let bytes = fixture("hostile/escape-sequences.txt");
        assert!(
            std::str::from_utf8(&bytes).is_ok(),
            "raw bytes belong in c1-controls.bin"
        );
        let needles: [(&str, &[u8]); 20] = [
            ("SGR", b"\x1b[31m"),
            ("clear screen", b"\x1b[2J"),
            ("cursor home", b"\x1b[H"),
            ("cursor up", b"\x1b[10A"),
            ("OSC 0", b"\x1b]0;pwned\x07"),
            ("OSC 52", b"\x1b]52;"),
            ("OSC 8 open", b"\x1b]8;;https://example.com\x1b\\"),
            ("OSC 8 close", b"\x1b]8;;\x1b\\"),
            ("DCS", b"\x1bP"),
            ("ST", b"\x1b\\"),
            ("C1 CSI as UTF-8", b"\xC2\x9B"),
            ("BEL", b"\x07"),
            ("backspace", b"\x08"),
            ("NUL", b"\x00"),
            ("DEL", b"\x7f"),
            ("RLO U+202E", "\u{202E}".as_bytes()),
            ("isolate U+2066", "\u{2066}".as_bytes()),
            ("PDI U+2069", "\u{2069}".as_bytes()),
            ("zero width space", "\u{200B}".as_bytes()),
            ("BOM inside line", "\u{FEFF}".as_bytes()),
        ];
        for (name, needle) in needles {
            assert!(contains(&bytes, needle), "missing: {name}");
        }
        let text = std::str::from_utf8(&bytes).unwrap();
        for c in ('\u{202A}'..='\u{202E}')
            .chain('\u{2066}'..='\u{2069}')
            .chain(['\u{200C}', '\u{200D}', '\u{2060}'])
        {
            assert!(text.contains(c), "missing U+{:04X}", c as u32);
        }
    }

    #[test]
    fn c1_controls_file_holds_raw_c1_bytes() {
        let bytes = fixture("hostile/c1-controls.bin");
        assert!(std::str::from_utf8(&bytes).is_err());
        for byte in [0x9Bu8, 0x9D, 0x90, 0x9C] {
            assert!(bytes.contains(&byte), "missing raw byte {byte:#04x}");
        }
    }

    #[test]
    fn emoji_file_has_the_pitfall_sequences() {
        let text = String::from_utf8(fixture("text/emoji.txt")).unwrap();
        for (name, needle) in [
            ("ZWJ family", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
            ("VS16", "\u{2764}\u{FE0F}"),
            ("VS15", "\u{2764}\u{FE0E}"),
            ("skin tone", "\u{1F44B}\u{1F3FD}"),
            ("flag", "\u{1F1FA}\u{1F1F8}"),
            ("keycap", "1\u{FE0F}\u{20E3}"),
        ] {
            assert!(text.contains(needle), "emoji.txt lacks {name}");
        }
    }

    #[test]
    fn nested_lists_are_deep_and_mixed() {
        let text = String::from_utf8(fixture("markdown/nested-lists.md")).unwrap();
        let deepest = text
            .lines()
            .filter(|l| {
                l.trim_start().starts_with(['-', '*'])
                    || l.trim_start().starts_with(|c: char| c.is_ascii_digit())
            })
            .map(|l| (l.len() - l.trim_start().len()) / 2)
            .max()
            .unwrap();
        assert!(deepest >= 6, "nesting only {deepest} levels deep");
        assert!(
            text.contains("- [ ] ") && text.contains("- [x] "),
            "no task items"
        );
        assert!(text.contains("```"), "no code block inside a list");
        assert!(
            text.lines().any(|l| l.starts_with("1. ")),
            "no ordered list"
        );
        assert!(
            text.lines().any(|l| l.starts_with("   ")
                && l.trim_start().starts_with("- ")
                && !l.starts_with("    ")),
            "no unordered item nested in an ordered one"
        );
    }

    #[test]
    fn wide_tables_stress_columns_alignment_code_and_pipes() {
        let text = String::from_utf8(fixture("markdown/wide-tables.md")).unwrap();
        let widest = text
            .lines()
            .filter(|l| l.starts_with('|'))
            .map(|l| l.matches('|').count() - 1)
            .max()
            .unwrap();
        assert!(widest >= 15, "widest table has {widest} columns");
        for (name, needle) in [
            ("left align", "|:--"),
            ("right align", "--:|"),
            ("centre align", ":-"),
            ("escaped pipe", "\\|"),
            ("inline code", "`"),
        ] {
            assert!(text.contains(needle), "wide-tables.md lacks {name}");
        }
        assert!(
            text.contains(":---:") || text.contains(":--:"),
            "no centred column"
        );
    }

    #[test]
    fn long_words_have_a_huge_token_and_a_long_url() {
        let text = String::from_utf8(fixture("text/long-words.txt")).unwrap();
        let longest = text.split_whitespace().map(str::len).max().unwrap();
        assert!(longest >= 500, "longest token is {longest} bytes");
        assert!(
            text.split_whitespace()
                .any(|t| t.starts_with("http") && t.len() >= 150),
            "no long URL"
        );
    }

    #[test]
    fn gen_large_parses_arguments() {
        let args = |v: &[&str]| {
            v.iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .into_iter()
        };
        let asked = |bytes, kind, out: Option<&str>| {
            Ok(GenLarge {
                bytes,
                kind,
                out: out.map(PathBuf::from),
            })
        };
        assert_eq!(
            parse_gen_large(args(&["--bytes", "10"])),
            asked(10, Kind::Text, None)
        );
        assert_eq!(
            parse_gen_large(args(&["--bytes", "10", "--out", "x"])),
            asked(10, Kind::Text, Some("x"))
        );
        for (name, kind) in [
            ("text", Kind::Text),
            ("markdown", Kind::Markdown),
            ("rust", Kind::Rust),
        ] {
            assert_eq!(
                parse_gen_large(args(&["--kind", name, "--bytes", "2048"])),
                asked(2048, kind, None),
                "{name}"
            );
        }
        assert!(parse_gen_large(args(&["--bytes", "2048", "--kind", "pdf"])).is_err());
        assert!(parse_gen_large(args(&["--bytes", "100", "--kind", "rust"])).is_err());
        assert!(parse_gen_large(args(&[])).is_err());
        assert!(parse_gen_large(args(&["--bytes"])).is_err());
        assert!(parse_gen_large(args(&["--bytes", "many"])).is_err());
        assert!(parse_gen_large(args(&["--bytes", "1", "--bogus", "2"])).is_err());
    }

    #[test]
    fn generator_produces_exact_byte_count_and_valid_utf8() {
        for size in [0, 1, 100, 1000, 12345, 65537] {
            let text = large_text(size);
            assert_eq!(text.len(), size);
        }
    }

    /// The sizes the ordinary generators are checked at: the smallest
    /// they take, odd ones, the start-up budget's 100 KiB and 2 MiB.
    const ORDINARY_SIZES: [usize; 5] = [1024, 4097, 33333, 102_400, 2 * 1024 * 1024];

    /// About 51 bytes a line: 100 KiB is 2 000 lines.
    fn ordinary_lines(bytes: usize) -> usize {
        bytes * 2000 / 102_400
    }

    #[test]
    fn ordinary_kinds_have_the_exact_size_and_about_51_bytes_a_line() {
        for kind in [Kind::Markdown, Kind::Rust] {
            for bytes in ORDINARY_SIZES {
                let text = kind.generate(bytes);
                assert_eq!(text.len(), bytes, "{kind:?}");
                assert!(text.ends_with('\n'), "{kind:?} {bytes}");
                assert_eq!(text.lines().count(), ordinary_lines(bytes), "{kind:?}");
                assert!(text.is_ascii(), "{kind:?} {bytes}");
                assert!(
                    text.lines().all(|line| line.len() < 100),
                    "{kind:?} {bytes}: a line of 100 bytes or more"
                );
            }
        }
        assert_eq!(Kind::Markdown.generate(102_400).lines().count(), 2000);
    }

    #[test]
    fn ordinary_kinds_are_deterministic_and_begin_alike_at_every_size() {
        for kind in [Kind::Markdown, Kind::Rust] {
            assert_eq!(kind.generate(50_000), kind.generate(50_000), "{kind:?}");
            let first = |bytes| kind.generate(bytes).lines().next().map(String::from);
            assert!(first(1024).is_some_and(|line| !line.is_empty()), "{kind:?}");
            assert_eq!(first(1024), first(102_400), "{kind:?}: the first line");
        }
    }

    #[test]
    fn the_markdown_kind_has_headings_of_three_depths_paragraphs_lists_and_rust_blocks() {
        let text = Kind::Markdown.generate(102_400);
        let lines: Vec<&str> = text.lines().collect();
        for depth in ["# ", "## ", "### "] {
            assert!(
                lines.iter().any(|l| l.starts_with(depth)),
                "no heading `{depth}`"
            );
        }
        assert!(lines[0].starts_with("# "), "it starts with a heading");
        assert!(lines.iter().filter(|l| l.starts_with("- ")).count() > 100);
        let prose = |l: &&&str| l.starts_with(|c: char| c.is_ascii_alphabetic());
        assert!(lines.iter().filter(prose).count() > 100, "few paragraphs");
        let opened = lines.iter().filter(|l| **l == "```rust").count();
        let fences = lines.iter().filter(|l| l.starts_with("```")).count();
        assert!(opened > 20, "{opened} rust blocks");
        assert_eq!(fences, 2 * opened, "every block is closed");
    }

    #[test]
    fn the_rust_kind_has_functions_comments_and_strings_balanced() {
        let text = Kind::Rust.generate(102_400);
        assert!(text.starts_with("//! "), "it starts with a module comment");
        assert!(text.matches("\npub fn ").count() > 100, "few functions");
        assert!(text.matches("    // ").count() > 100, "few comments");
        assert!(text.matches("/// ").count() > 100, "few doc comments");
        assert!(text.matches(" = \"").count() > 100, "few strings");
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        assert_eq!(text.matches('"').count() % 2, 0);
    }

    #[test]
    fn write_generated_writes_the_requested_size() {
        let dir = std::env::temp_dir().join(format!("xtask-fixtures-{}", std::process::id()));
        let file = dir.join("nested").join("large.txt");
        for size in [0, 1, 256, 1000] {
            write_generated(&file, Kind::Text, size).expect("write_generated failed");
            let content = fs::read(&file).expect("read back");
            assert_eq!(content.len(), size);
            assert!(std::str::from_utf8(&content).is_ok());
        }
        fs::remove_dir_all(&dir).expect("clean up");
    }
}
