//! Every language `detect_language` names is highlighted when the
//! bundled syntax set has a syntax for it. The table is read from the
//! source of `codeless-source`, so a language added there is caught here.

use std::collections::BTreeSet;

use codeless_highlight::{Highlighter, SyntectHighlighter, resolve_language, validate_spans};

/// The distinct language names of `detect_language`'s extension table.
fn detected_languages() -> BTreeSet<&'static str> {
    let source = include_str!("../../codeless-source/src/detect.rs");
    let table = source
        .split("const EXTENSIONS")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .expect("detect.rs has an EXTENSIONS table");
    table
        .lines()
        .filter_map(|line| {
            let mut quoted = line.split('"').skip(1).step_by(2);
            quoted.next()?;
            quoted.next()
        })
        .collect()
}

/// A few lines of each language: a comment and a construct of its own.
fn sample(language: &str) -> &'static str {
    match language {
        "rust" => "// c\nfn main() {}\n",
        "python" => "# c\ndef f(): pass\n",
        "javascript" => "// c\nfunction f() {}\n",
        "typescript" => "// c\nfunction f(): void {}\n",
        "c" => "// c\nint main() { return 0; }\n",
        "cpp" => "// c\nclass A {};\n",
        "csharp" => "// c\nclass A {}\n",
        "go" => "// c\nfunc main() {}\n",
        "java" => "// c\nclass A {}\n",
        "kotlin" => "// c\nfun main() {}\n",
        "scala" => "// c\nobject A {}\n",
        "swift" => "// c\nfunc f() {}\n",
        "ruby" => "# c\ndef f; end\n",
        "php" => "<?php\n// c\nfunction f() {}\n",
        "perl" => "# c\nsub f { }\n",
        "lua" => "-- c\nfunction f() end\n",
        "r" => "# c\nf <- function() 1\n",
        "haskell" => "-- c\nmain = print 1\n",
        "ocaml" => "(* c *)\nlet x = 1\n",
        "elixir" => "# c\ndefmodule A do\nend\n",
        "erlang" => "% c\n-module(a).\n",
        "clojure" => "; c\n(defn f [] 1)\n",
        "dart" => "// c\nvoid main() {}\n",
        "zig" => "// c\nconst x = 1;\n",
        "shell" => "# c\nif true; then echo 1; fi\n",
        "fish" => "# c\nif true\nend\n",
        "powershell" => "# c\nfunction F { }\n",
        "batch" => "REM c\n@echo off\n",
        "sql" => "-- c\nSELECT 1;\n",
        "toml" => "# c\na = 1\n",
        "yaml" => "# c\na: 1\n",
        "json" => "{\"a\": 1}\n",
        "html" => "<!-- c -->\n<p>x</p>\n",
        "xml" => "<!-- c -->\n<a/>\n",
        "css" => "/* c */\na { color: red; }\n",
        "scss" => "// c\na { color: red; }\n",
        "sass" => "// c\na\n  color: red\n",
        "less" => "// c\na { color: red; }\n",
        "ini" => "; c\n[a]\nb=1\n",
        "diff" => "--- a\n+++ b\n@@ -1 +1 @@\n-x\n+y\n",
        "latex" => "% c\n\\section{a}\n",
        "cmake" => "# c\nproject(a)\n",
        "makefile" => "# c\nall:\n\techo 1\n",
        "dockerfile" => "# c\nFROM a\n",
        "julia" => "# c\nfunction f() end\n",
        "awk" => "# c\nBEGIN { }\n",
        "lisp" => "; c\n(defun f () 1)\n",
        "scheme" => "; c\n(define x 1)\n",
        other => panic!("add a sample for the detected language {other}"),
    }
}

/// The detected languages the bundled syntax set has no syntax for.
const WITHOUT_SYNTAX: &[&str] = &["powershell"];

/// The detected languages with a syntax whose scopes (`markup.*`) the
/// token taxonomy leaves plain.
const ALL_PLAIN: &[&str] = &["diff"];

#[test]
fn every_detected_language_with_a_syntax_has_token_spans() {
    let highlighter = SyntectHighlighter::new();
    let mut unresolved = Vec::new();
    let mut plain = Vec::new();
    for language in detected_languages() {
        let text = sample(language);
        let Some(id) = resolve_language(language) else {
            unresolved.push(language);
            continue;
        };
        assert_eq!(id.as_str(), language);
        let spans = highlighter.highlight(id, text, None).spans;
        assert_eq!(validate_spans(text, &spans), Ok(()), "{language}");
        if spans.is_empty() {
            plain.push(language);
        }
    }
    assert_eq!(unresolved, WITHOUT_SYNTAX);
    assert_eq!(plain, ALL_PLAIN);
}

#[test]
fn the_table_has_the_languages_it_should() {
    let languages = detected_languages();
    assert!(languages.len() >= 44, "{languages:?}");
    for language in ["rust", "csharp", "julia", "awk", "scheme"] {
        assert!(languages.contains(language), "{language}");
    }
}
