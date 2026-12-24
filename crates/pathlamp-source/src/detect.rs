//! Language detection: extension, file name, shebang, mode line.

use pathlamp_text::byte_order_mark_len;
use std::path::Path;

/// Extension (lower case) to language name. The names that appear here
/// are the names that exist: a mode line can only name one of them.
const EXTENSIONS: &[(&str, &str)] = &[
    ("rs", "rust"),
    ("py", "python"),
    ("pyi", "python"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "javascript"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "typescript"),
    ("c", "c"),
    ("h", "c"),
    ("cc", "cpp"),
    ("cpp", "cpp"),
    ("cxx", "cpp"),
    ("hpp", "cpp"),
    ("hh", "cpp"),
    ("hxx", "cpp"),
    ("cs", "csharp"),
    ("go", "go"),
    ("java", "java"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("scala", "scala"),
    ("swift", "swift"),
    ("rb", "ruby"),
    ("php", "php"),
    ("pl", "perl"),
    ("pm", "perl"),
    ("lua", "lua"),
    ("r", "r"),
    ("hs", "haskell"),
    ("ml", "ocaml"),
    ("mli", "ocaml"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("erl", "erlang"),
    ("clj", "clojure"),
    ("dart", "dart"),
    ("zig", "zig"),
    ("sh", "shell"),
    ("bash", "shell"),
    ("zsh", "shell"),
    ("ksh", "shell"),
    ("fish", "fish"),
    ("ps1", "powershell"),
    ("bat", "batch"),
    ("cmd", "batch"),
    ("sql", "sql"),
    ("toml", "toml"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("json", "json"),
    ("jsonc", "json"),
    ("html", "html"),
    ("htm", "html"),
    ("xml", "xml"),
    ("css", "css"),
    ("scss", "scss"),
    ("sass", "sass"),
    ("less", "less"),
    ("ini", "ini"),
    ("diff", "diff"),
    ("patch", "diff"),
    ("tex", "latex"),
    ("cmake", "cmake"),
    ("mk", "makefile"),
    ("dockerfile", "dockerfile"),
    ("jl", "julia"),
    ("awk", "awk"),
    ("lisp", "lisp"),
    ("el", "lisp"),
    ("cl", "lisp"),
    ("scm", "scheme"),
    ("ss", "scheme"),
];

/// Whole file names (lower case) to language name, for files without a
/// telling extension.
const FILE_NAMES: &[(&str, &str)] = &[
    ("dockerfile", "dockerfile"),
    ("containerfile", "dockerfile"),
    ("makefile", "makefile"),
    ("gnumakefile", "makefile"),
    ("rakefile", "ruby"),
    ("gemfile", "ruby"),
    ("cmakelists.txt", "cmake"),
    (".bashrc", "shell"),
    (".bash_profile", "shell"),
    (".zshrc", "shell"),
    (".profile", "shell"),
];

/// Shebang interpreters (lower case, version digits removed) to
/// language name.
const INTERPRETERS: &[(&str, &str)] = &[
    ("sh", "shell"),
    ("bash", "shell"),
    ("zsh", "shell"),
    ("dash", "shell"),
    ("ksh", "shell"),
    ("ash", "shell"),
    ("fish", "fish"),
    ("python", "python"),
    ("node", "javascript"),
    ("nodejs", "javascript"),
    ("deno", "javascript"),
    ("bun", "javascript"),
    ("ts-node", "typescript"),
    ("ruby", "ruby"),
    ("perl", "perl"),
    ("php", "php"),
    ("lua", "lua"),
    ("rscript", "r"),
];

/// Names a mode line may use for a language that has another name here.
const MODE_ALIASES: &[(&str, &str)] = &[
    ("c++", "cpp"),
    ("sh", "shell"),
    ("bash", "shell"),
    ("shell-script", "shell"),
    ("js", "javascript"),
    ("js2", "javascript"),
    ("py", "python"),
    ("rs", "rust"),
    ("yml", "yaml"),
    ("ts", "typescript"),
    ("rb", "ruby"),
];

/// Extensions (lower case) of files that are prose, not code: they open as
/// `text` unless something else names a language.
const PROSE_EXTENSIONS: &[&str] = &[
    "txt", "text", "log", "csv", "tsv", "rst", "adoc", "org", "env",
];

/// How many lines at the start and at the end of a file are searched for
/// a mode line.
const MODE_LINE_SPAN: usize = 5;

/// The lower-case language name of the file `path` with content `text`,
/// or `None` when nothing recognises it. Tried in this order: the
/// extension, the file name, a `#!` line, an Emacs or vim mode line.
pub fn detect_language(path: &str, text: &str) -> Option<&'static str> {
    by_extension(path)
        .or_else(|| by_file_name(path))
        .or_else(|| by_shebang(text))
        .or_else(|| by_mode_line(text))
}

/// Whether a file opens as a `source` document: it has a detected
/// language, or an extension that is not a prose one. A file without an
/// extension and without a detected language is plain text.
pub fn is_source(path: &str, text: &str) -> bool {
    detect_language(path, text).is_some()
        || extension(path).is_some_and(|ext| !PROSE_EXTENSIONS.contains(&ext.as_str()))
}

fn extension(path: &str) -> Option<String> {
    let ext = Path::new(path).extension()?;
    Some(ext.to_string_lossy().to_lowercase())
}

fn lookup(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn by_extension(path: &str) -> Option<&'static str> {
    lookup(EXTENSIONS, &extension(path)?)
}

fn by_file_name(path: &str) -> Option<&'static str> {
    let name = Path::new(path)
        .file_name()?
        .to_string_lossy()
        .to_lowercase();
    lookup(FILE_NAMES, &name).or_else(|| name.strip_prefix("dockerfile.").map(|_| "dockerfile"))
}

/// The interpreter named by a `#!` first line: `env` and its options and
/// variable assignments are skipped, the directory and trailing version
/// digits are dropped. A byte order mark can be before the `#!`.
fn by_shebang(text: &str) -> Option<&'static str> {
    let first = text[byte_order_mark_len(text)..].lines().next()?;
    let command = first.strip_prefix("#!")?;
    let mut words = command.split_whitespace();
    let mut program = words.next()?;
    if basename(program) == "env" {
        program = words.find(|w| !w.starts_with('-') && !w.contains('='))?;
    }
    let name = basename(program)
        .to_lowercase()
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.')
        .to_owned();
    lookup(INTERPRETERS, &name)
}

fn basename(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// The language a mode line in the first or last few lines names.
fn by_mode_line(text: &str) -> Option<&'static str> {
    let lines: Vec<&str> = text.lines().collect();
    let head = lines.iter().take(MODE_LINE_SPAN);
    let tail = lines.iter().skip(MODE_LINE_SPAN).rev().take(MODE_LINE_SPAN);
    head.chain(tail)
        .find_map(|line| emacs_mode(line).or_else(|| vim_filetype(line)))
        .and_then(known)
}

/// The language named by an Emacs `-*- ... -*-` line: either the lone
/// word inside, or the value of its `mode:` entry.
fn emacs_mode(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("-*-")?;
    let (inner, _) = rest.split_once("-*-")?;
    inner.split(';').map(str::trim).find_map(|entry| {
        match entry.split_once(':') {
            Some((key, value)) => key.trim().eq_ignore_ascii_case("mode").then_some(value),
            None => Some(entry),
        }
        .map(|name| name.trim().to_lowercase())
    })
}

/// The language named by a vim `vim:`, `vi:` or `ex:` line's `ft=` or
/// `filetype=` option.
fn vim_filetype(line: &str) -> Option<String> {
    if !["vim:", "vi:", "ex:"].iter().any(|tag| line.contains(tag)) {
        return None;
    }
    let (_, after) = ["filetype=", "ft="]
        .iter()
        .find_map(|option| line.split_once(option))?;
    let name: String = after
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != ':' && *c != ',')
        .collect();
    Some(name.to_lowercase())
}

/// The language called `name` by a mode line, if it is one that exists.
fn known(name: String) -> Option<&'static str> {
    let name = lookup(MODE_ALIASES, &name).unwrap_or(&name);
    EXTENSIONS
        .iter()
        .map(|(_, language)| *language)
        .find(|language| language == &name)
}
