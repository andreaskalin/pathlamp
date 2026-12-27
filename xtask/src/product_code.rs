//! The lines of the workspace's product code, for the checks that look
//! for a use of something in them.
//!
//! It reads lines, as rustfmt leaves them: a comment line is no code, and
//! a test module ends at the brace in the column it began in.

use std::path::{Path, PathBuf};

use crate::temp_grep::collect;

/// A line of code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Counted from 1.
    pub number: usize,
    /// The line without the white space around it.
    pub code: String,
}

/// The files of product code under `root`: `crates/*/src` of each crate
/// whose name `wanted` accepts, but their test modules. Each has its path
/// relative to `root`, `/` separated, and its lines of code.
pub fn files(root: &Path, wanted: impl Fn(&str) -> bool) -> Vec<(String, Vec<Line>)> {
    let mut files = Vec::new();
    if let Ok(crates) = std::fs::read_dir(root.join("crates")) {
        for krate in crates.flatten() {
            if wanted(&krate.file_name().to_string_lossy()) {
                collect(&krate.path().join("src"), &mut files);
            }
        }
    }
    files.sort();
    let sources: Vec<(PathBuf, Source)> = files
        .into_iter()
        .filter_map(|file| {
            let source = read(&std::fs::read_to_string(&file).ok()?);
            Some((file, source))
        })
        .collect();
    let test_files: Vec<PathBuf> = sources
        .iter()
        .flat_map(|(file, source)| {
            let dir = directory_of_modules(file);
            source.test_modules.iter().map(move |name| dir.join(name))
        })
        .collect();
    sources
        .into_iter()
        .filter(|(file, _)| {
            // `checks` is in `checks.rs`, or in `checks/`.
            let is_test =
                |module: &PathBuf| file.starts_with(module) || *file == module.with_extension("rs");
            !test_files.iter().any(is_test)
        })
        .map(|(file, source)| {
            let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();
            (name.replace('\\', "/"), source.lines)
        })
        .collect()
}

/// Whether `code` has `name` where no longer name has it.
pub fn has_word(code: &str, name: &str) -> bool {
    word_at(code, name).next().is_some()
}

/// The places in `code` where `name` stands and no longer name has it.
pub fn word_at<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let in_a_word = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(name)
        .map(|(at, _)| at)
        .filter(move |at| {
            !code[..*at].ends_with(in_a_word) && !code[at + name.len()..].starts_with(in_a_word)
        })
}

/// What the checks need of one file.
struct Source {
    lines: Vec<Line>,
    /// The test modules that are in files of their own.
    test_modules: Vec<String>,
}

fn read(text: &str) -> Source {
    let mut source = Source {
        lines: Vec::new(),
        test_modules: Vec::new(),
    };
    // After the attribute of a test, until the item it belongs to.
    let mut for_test = false;
    // The line that ends the test module being passed over.
    let mut end: Option<String> = None;
    for (number, line) in (1..).zip(text.lines()) {
        if let Some(last) = &end {
            if line == last {
                end = None;
            }
            continue;
        }
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        if code.starts_with("#[cfg(test)]") || code.starts_with("#[cfg(all(test,") {
            for_test = true;
            continue;
        }
        if for_test && code.starts_with("#[") {
            continue;
        }
        if std::mem::take(&mut for_test)
            && let Some(module) = module_of(code)
        {
            if let Some(name) = module.strip_suffix(';') {
                source.test_modules.push(name.to_owned());
                continue;
            }
            if module.ends_with('{') {
                let indent = &line[..line.len() - code.len()];
                end = Some(format!("{indent}}}"));
                continue;
            }
        }
        source.lines.push(Line {
            number,
            code: code.trim_end().to_owned(),
        });
    }
    source
}

/// What follows `mod` in a line that begins a module.
fn module_of(code: &str) -> Option<&str> {
    let item = match code.strip_prefix("pub") {
        Some(rest) => rest.split_once(' ')?.1,
        None => code,
    };
    item.strip_prefix("mod ").map(str::trim_end)
}

/// The directory in which the modules declared in `file` have their
/// files.
fn directory_of_modules(file: &Path) -> PathBuf {
    let names_its_directory = ["lib.rs", "main.rs", "mod.rs"];
    if names_its_directory.iter().any(|name| file.ends_with(name)) {
        file.parent().unwrap_or(file).to_owned()
    } else {
        file.with_extension("")
    }
}
