//! Text or binary, and which document kind a file would open as, without
//! opening it. The extension decides first; only an unrecognised
//! extension makes the content count.

use std::io::{self, Read};
use std::path::Path;

use pathlamp_platform::regular::{self, Patience, Unread};

/// How many bytes of a file are sniffed for a NUL byte.
const SNIFF_BLOCK: usize = 8192;

/// Extensions (lower case) that mean markdown: the common ones for
/// CommonMark/GFM files.
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn"];

const SOURCE: &[&str] = &[
    "rs", "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "cs", "go", "java", "kt", "kts", "scala",
    "swift", "m", "mm", "py", "pyi", "rb", "php", "pl", "pm", "lua", "r", "jl", "ex", "exs", "erl",
    "hs", "ml", "mli", "clj", "dart", "zig", "nim", "v", "js", "mjs", "cjs", "jsx", "ts", "tsx",
    "vue", "svelte", "html", "htm", "css", "scss", "sass", "less", "sh", "bash", "zsh", "fish",
    "ps1", "bat", "cmd", "sql", "toml", "yaml", "yml", "json", "jsonc", "xml", "ini", "cfg",
    "conf", "proto", "graphql", "gql", "tf", "cmake", "gradle", "lock", "nix", "vim", "el", "lisp",
    "scm", "rkt", "asm", "s", "tex", "diff", "patch",
];

/// Extensions (lower case) of delimited files, which open as a table.
const TABLE: &[&str] = &["csv", "tsv"];

const TEXT: &[&str] = &["txt", "text", "log", "rst", "adoc", "org", "env"];

const BINARY: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "tif", "tiff", "psd", "heic", "avif", "mp3",
    "wav", "flac", "ogg", "m4a", "aac", "mp4", "mkv", "avi", "mov", "webm", "pdf", "zip", "gz",
    "tgz", "bz2", "xz", "zst", "7z", "rar", "tar", "o", "a", "so", "dylib", "dll", "exe", "obj",
    "lib", "class", "jar", "pyc", "wasm", "bin", "dat", "iso", "img", "db", "sqlite", "ttf", "otf",
    "woff", "woff2", "eot", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "rlib", "rmeta",
];

/// What a file is, by the document kind it would open as, or a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Markdown,
    Source,
    Table,
    Text,
    Binary,
}

impl Class {
    /// Text files can be opened as a document; binary files cannot.
    pub fn is_text(self) -> bool {
        self != Class::Binary
    }
}

/// Classifies the file at `path`. A known extension decides without the
/// file being read; otherwise the first block is read and a NUL byte
/// makes the file binary. Fails when the file has to be read and cannot
/// be, and for a named pipe, a socket and a device, whatever the
/// extension: the error says which it is, and it is not opened.
pub fn classify(path: &Path) -> io::Result<Class> {
    match regular::look(path) {
        Err(special @ Unread::Refused(_)) => Err(special.into()),
        // Without a file the extension may still decide.
        Ok(()) | Err(Unread::Failed(_)) => classify_regular(path, &Patience::default()),
    }
}

/// [`classify`] for a `path` that was just found to be a regular file,
/// opened within `patience`.
pub(crate) fn classify_regular(path: &Path, patience: &Patience) -> io::Result<Class> {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let ext = ext.to_ascii_lowercase();
        let ext = ext.as_str();
        if MARKDOWN_EXTENSIONS.contains(&ext) {
            return Ok(Class::Markdown);
        }
        if SOURCE.contains(&ext) {
            return Ok(Class::Source);
        }
        if TABLE.contains(&ext) {
            return Ok(Class::Table);
        }
        if TEXT.contains(&ext) {
            return Ok(Class::Text);
        }
        if BINARY.contains(&ext) {
            return Ok(Class::Binary);
        }
    }
    let mut block = Vec::with_capacity(SNIFF_BLOCK);
    regular::open_within(path, patience)?
        .take(SNIFF_BLOCK as u64)
        .read_to_end(&mut block)?;
    Ok(if block.contains(&0) {
        Class::Binary
    } else {
        Class::Text
    })
}
