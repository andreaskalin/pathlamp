//! `show::parents` over output captured from a real `git show
//! --format=raw --no-color --no-ext-diff --no-textconv
//! --no-show-signature --end-of-options <id>` (git 2.43), and the
//! argument list of `call::show_call`.
//!
//! The fixtures come from a scratch repository built with
//! `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and fixed
//! dates: `show-root.raw` is the root commit (no `parent` line),
//! `show-one-parent.raw` the second commit, whose message body has
//! lines that read `parent 0123 here.` and `parent 4567` (indented, as
//! git prints a message), `show-merge.raw` a merge of two parents,
//! `show-blob.raw` a blob (`HEAD:notes.txt`) and `show-tree.raw` a tree
//! (`HEAD^{tree}`), for which git prints no commit header.

use codeless_git::call::show_call;
use codeless_git::show::{parents, readable_header, show_document};

const ROOT: &[u8] = include_bytes!("fixtures/show-root.raw");
const ONE_PARENT: &[u8] = include_bytes!("fixtures/show-one-parent.raw");
const MERGE: &[u8] = include_bytes!("fixtures/show-merge.raw");
const BLOB: &[u8] = include_bytes!("fixtures/show-blob.raw");
const TREE: &[u8] = include_bytes!("fixtures/show-tree.raw");

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn the_root_commit_has_no_parents() {
    assert_eq!(parents(text(ROOT)), Vec::<String>::new());
}

#[test]
fn an_ordinary_commit_has_its_one_parent_and_not_the_lines_of_its_message() {
    assert_eq!(
        parents(text(ONE_PARENT)),
        ["baa4ca09d74cec52794eab3c96dd2d158c981828"]
    );
}

#[test]
fn a_merge_has_both_parents_in_git_s_order() {
    assert_eq!(
        parents(text(MERGE)),
        [
            "58939bf0d61346d683d128e0172a740633b8a801",
            "be9d646082bde39eea0b49eb002dcaf1eff0306f",
        ]
    );
}

#[test]
fn a_blob_or_a_tree_has_no_header_and_so_no_parents() {
    assert_eq!(parents(text(BLOB)), Vec::<String>::new());
    assert_eq!(parents(text(TREE)), Vec::<String>::new());
}

#[test]
fn a_parent_line_after_the_header_is_not_a_parent() {
    // The header ends at the first empty line: what follows is the
    // message and the diff, whatever it says.
    let output = "commit 1111111111111111111111111111111111111111\n\
                  tree 2222222222222222222222222222222222222222\n\
                  author A <a@example.com> 1700000000 +0000\n\
                  committer A <a@example.com> 1700000000 +0000\n\
                  \n\
                  parent 3333333333333333333333333333333333333333\n\
                  \n\
                  +parent 4444444444444444444444444444444444444444\n";
    assert_eq!(parents(output), Vec::<String>::new());
}

#[test]
fn empty_output_has_no_parents() {
    assert_eq!(parents(""), Vec::<String>::new());
}

#[test]
fn show_call_switches_off_what_runs_programs_and_ends_options_before_the_id() {
    assert_eq!(
        show_call("2d016fce").args,
        [
            "show",
            "--format=raw",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-show-signature",
            "--end-of-options",
            "2d016fce",
        ]
    );
}

#[test]
fn show_call_passes_the_id_as_one_argument_as_written() {
    for id in ["HEAD", "HEAD~1", "main:notes.txt", "a b", "HEAD^{tree}"] {
        let call = show_call(id);
        assert_eq!(call.args.last().map(String::as_str), Some(id), "{id}");
        assert_eq!(call.args[call.args.len() - 2], "--end-of-options", "{id}");
    }
}

/// The class of each line's last span.
fn classes(text: &str) -> Vec<String> {
    show_document("abc", text)
        .blocks
        .iter()
        .map(|b| {
            b.spans
                .last()
                .and_then(|s| s.class.clone())
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn a_commit_s_header_is_meta_and_its_message_context() {
    let text = "commit abc\nauthor A <a@b> 1 +0000\n\n    message\n\ndiff --git a/f b/f\n";
    assert_eq!(
        classes(text),
        [
            "diff.meta",
            "diff.meta",
            "diff.context",
            "diff.context",
            "diff.context",
            "diff.meta"
        ]
    );
}

#[test]
fn an_object_that_is_no_commit_is_context_before_any_section() {
    assert_eq!(
        classes("tree HEAD\n\nnotes.txt\n"),
        ["diff.context", "diff.context", "diff.context"]
    );
}

const HEADER: &str = "commit abc\ntree def\nparent 123\n\
author Demo <demo@example.com> 1796910962 +0100\n\
committer Bob B <bob@example.com> 1700000100 -0500\n\nmessage\n";

#[test]
fn the_author_and_committer_dates_are_readable_each_in_its_own_zone() {
    let out = readable_header(HEADER);
    assert!(
        out.contains("\nauthor Demo <demo@example.com> 2026-12-10 14:56 +0100\n"),
        "{out}"
    );
    assert!(
        out.contains("\ncommitter Bob B <bob@example.com> 2023-11-14 17:15 -0500\n"),
        "{out}"
    );
    assert!(
        out.starts_with("commit abc\ntree def\nparent 123\n"),
        "{out}"
    );
    assert!(out.ends_with("\n\nmessage\n"), "{out}");
}

#[test]
fn a_malformed_author_line_stays_as_git_wrote_it() {
    for bad in [
        "author Demo <demo@example.com> soon +0100",
        "author Demo <demo@example.com> 1700000100 +01",
        "author Demo <demo@example.com> 1700000100",
        "author no angle brackets 1700000100 +0100",
    ] {
        let text = format!("commit abc\n{bad}\ncommitter C <c@e> 1700000100 +0000\n\nm\n");
        let out = readable_header(&text);
        assert!(out.contains(&format!("\n{bad}\n")), "{out}");
        assert!(
            out.contains("committer C <c@e> 2023-11-14 22:15 +0000"),
            "{out}"
        );
    }
}

#[test]
fn author_lines_in_the_message_or_in_a_non_commit_are_untouched() {
    let in_message =
        "commit abc\n\n    author X <x@y> 1700000100 +0000\nauthor X <x@y> 1700000100 +0000\n";
    assert_eq!(readable_header(in_message), in_message);
    let blob = "author X <x@y> 1700000100 +0000\n";
    assert_eq!(readable_header(blob), blob);
}

#[test]
fn the_document_shows_the_readable_dates_and_its_parents_are_unchanged() {
    let doc = show_document("abc", HEADER);
    let lines: Vec<String> = doc
        .blocks
        .iter()
        .map(|b| b.spans.iter().map(|s| s.text.as_str()).collect())
        .collect();
    assert!(
        lines
            .iter()
            .any(|l| l == "author Demo <demo@example.com> 2026-12-10 14:56 +0100"),
        "{lines:?}"
    );
    assert_eq!(parents(HEADER), ["123"]);
}
