//! Language detection: extension, file name, shebang, mode line, in that
//! order; and the rule that decides between `source` and `text`.

use pathlamp_source::{detect_language, is_source};

fn lang(path: &str, text: &str) -> Option<&'static str> {
    detect_language(path, text)
}

#[test]
fn the_extension_names_the_language() {
    for (path, want) in [
        ("src/main.rs", "rust"),
        ("tool.py", "python"),
        ("stubs.pyi", "python"),
        ("a.js", "javascript"),
        ("a.mjs", "javascript"),
        ("a.ts", "typescript"),
        ("a.tsx", "typescript"),
        ("a.c", "c"),
        ("a.h", "c"),
        ("a.cpp", "cpp"),
        ("a.hpp", "cpp"),
        ("a.go", "go"),
        ("A.java", "java"),
        ("a.sh", "shell"),
        ("a.bash", "shell"),
        ("Cargo.toml", "toml"),
        ("ci.yml", "yaml"),
        ("ci.yaml", "yaml"),
        ("a.json", "json"),
        ("a.html", "html"),
        ("a.css", "css"),
        ("a.rb", "ruby"),
        ("a.sql", "sql"),
        ("a.patch", "diff"),
        ("build.mk", "makefile"),
        ("x.dockerfile", "dockerfile"),
    ] {
        assert_eq!(lang(path, ""), Some(want), "{path}");
    }
}

#[test]
fn the_extension_names_julia_awk_lisp_and_scheme() {
    for (path, want) in [
        ("a.jl", "julia"),
        ("a.awk", "awk"),
        ("a.lisp", "lisp"),
        ("a.el", "lisp"),
        ("a.cl", "lisp"),
        ("a.scm", "scheme"),
        ("a.ss", "scheme"),
    ] {
        assert_eq!(lang(path, ""), Some(want), "{path}");
    }
}

#[test]
fn the_extension_is_matched_without_regard_to_case() {
    assert_eq!(lang("MAIN.RS", ""), Some("rust"));
    assert_eq!(lang("Script.Py", ""), Some("python"));
}

#[test]
fn only_the_last_extension_counts() {
    assert_eq!(lang("archive.tar.rs", ""), Some("rust"));
    assert_eq!(lang("main.rs.bak", ""), None);
}

#[test]
fn a_file_name_without_extension_names_the_language() {
    for (path, want) in [
        ("Dockerfile", "dockerfile"),
        ("docker/Dockerfile", "dockerfile"),
        ("Dockerfile.dev", "dockerfile"),
        ("Containerfile", "dockerfile"),
        ("Makefile", "makefile"),
        ("GNUmakefile", "makefile"),
        ("makefile", "makefile"),
        ("Rakefile", "ruby"),
        ("Gemfile", "ruby"),
        (".bashrc", "shell"),
        (".zshrc", "shell"),
        ("CMakeLists.txt", "cmake"),
    ] {
        assert_eq!(lang(path, ""), Some(want), "{path}");
    }
}

#[test]
fn the_extension_wins_over_the_file_name() {
    assert_eq!(lang("Makefile.py", ""), Some("python"));
}

#[test]
fn a_shebang_names_the_language_of_a_file_without_a_known_extension() {
    for (text, want) in [
        ("#!/bin/sh\necho\n", "shell"),
        ("#!/usr/bin/env bash\n", "shell"),
        ("#!/usr/bin/python3\n", "python"),
        ("#!/usr/bin/env python3.11\n", "python"),
        ("#!/usr/bin/env -S python3 -u\n", "python"),
        ("#!/usr/bin/env FOO=1 ruby\n", "ruby"),
        ("#! /usr/bin/node\n", "javascript"),
        ("#!/usr/bin/perl -w\n", "perl"),
        ("#!/usr/bin/env zsh", "shell"),
    ] {
        assert_eq!(lang("run", text), Some(want), "{text:?}");
    }
}

#[test]
fn a_shebang_only_counts_on_the_first_line() {
    assert_eq!(lang("run", "\n#!/bin/sh\n"), None);
    assert_eq!(lang("run", "echo\n#!/bin/sh\n"), None);
}

#[test]
fn an_unknown_interpreter_names_nothing() {
    assert_eq!(lang("run", "#!/usr/bin/frobnicate\n"), None);
    assert_eq!(lang("run", "#!\n"), None);
    assert_eq!(lang("run", "#!/usr/bin/env\n"), None);
}

#[test]
fn the_extension_wins_over_the_shebang() {
    assert_eq!(lang("tool.rb", "#!/bin/sh\n"), Some("ruby"));
}

#[test]
fn an_emacs_mode_line_names_the_language() {
    for (text, want) in [
        ("# -*- mode: python -*-\n", "python"),
        ("/* -*- mode: C++; indent-tabs-mode: nil -*- */\n", "cpp"),
        ("; -*- Mode: Ruby -*-\n", "ruby"),
        ("# -*- python -*-\n", "python"),
        ("# -*- coding: utf-8; mode: sh -*-\n", "shell"),
        ("\n\n# -*- mode: python -*-\n", "python"),
    ] {
        assert_eq!(lang("notes", text), Some(want), "{text:?}");
    }
}

#[test]
fn a_vim_mode_line_names_the_language() {
    for (text, want) in [
        ("# vim: set ft=python :\n", "python"),
        ("# vim: ft=ruby\n", "ruby"),
        ("// vim:set filetype=cpp ts=4:\n", "cpp"),
        ("# vi: ft=sh\n", "shell"),
        ("# ex: set ft=yaml:\n", "yaml"),
    ] {
        assert_eq!(lang("notes", text), Some(want), "{text:?}");
    }
}

#[test]
fn a_mode_line_is_looked_for_at_the_start_and_the_end_only() {
    let middle = format!(
        "{}# -*- mode: python -*-\n{}",
        "x\n".repeat(20),
        "y\n".repeat(20)
    );
    assert_eq!(lang("notes", &middle), None);
    let end = format!("{}# vim: ft=python\n", "x\n".repeat(20));
    assert_eq!(lang("notes", &end), Some("python"));
}

#[test]
fn the_shebang_wins_over_a_mode_line() {
    assert_eq!(
        lang("run", "#!/bin/sh\n# -*- mode: python -*-\n"),
        Some("shell")
    );
}

#[test]
fn an_unknown_mode_names_nothing() {
    assert_eq!(lang("notes", "# -*- mode: frobnicate -*-\n"), None);
    assert_eq!(lang("notes", "# vim: ft=frobnicate\n"), None);
    assert_eq!(lang("notes", "# -*- mode: text -*-\n"), None);
}

#[test]
fn plain_files_have_no_language() {
    assert_eq!(lang("notes.txt", "hello\n"), None);
    assert_eq!(lang("README", "hello\n"), None);
    assert_eq!(lang("data.frobnicate", "hello\n"), None);
    assert_eq!(lang("", ""), None);
    assert_eq!(lang("-", "plain\n"), None);
}

#[test]
fn a_file_with_a_language_is_source() {
    assert!(is_source("main.rs", "fn main() {}\n"));
    assert!(is_source("Dockerfile", "FROM scratch\n"));
    assert!(is_source("run", "#!/bin/sh\n"));
    assert!(is_source("notes", "# vim: ft=python\n"));
}

#[test]
fn a_file_with_a_non_prose_extension_is_source_without_a_language() {
    assert!(is_source("data.frobnicate", "x\n"));
    assert!(is_source("layout.vue", "x\n"));
    assert!(is_source("app.conf", "x\n"));
}

#[test]
fn plain_text_stays_text() {
    for path in [
        "notes.txt",
        "NOTES.TXT",
        "a.text",
        "build.log",
        "a.csv",
        "a.tsv",
        "a.rst",
        "a.adoc",
        "a.org",
        "README",
        "-",
        "",
    ] {
        assert!(!is_source(path, "hello\n"), "{path}");
    }
}

#[test]
fn a_prose_extension_with_a_detected_language_is_source() {
    assert!(is_source("CMakeLists.txt", "project(x)\n"));
    assert!(is_source("script.txt", "#!/bin/sh\n"));
}

/// Release 2, front-matter-after-bom: editors on Windows put a byte order
/// mark before the `#!`.
#[test]
fn a_shebang_after_a_byte_order_mark_names_the_language() {
    for (text, want) in [
        ("\u{feff}#!/bin/sh\necho\n", "shell"),
        ("\u{feff}#!/usr/bin/env python3\r\n", "python"),
    ] {
        assert_eq!(lang("run", text), Some(want), "{text:?}");
        assert!(is_source("run", text), "{text:?}");
    }
}
