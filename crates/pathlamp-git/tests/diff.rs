//! `diff::parse`, `diff::sections`, `diff::diff_document` and
//! `diff::diff_document_added` over git's unified diff output, and the
//! argument list of `call::diff_call`.
//!
//! The literal outputs are as git 2.43 wrote them in a scratch
//! repository with no configuration (`git diff --no-color HEAD --
//! <path>`).
//!
//! What every document test expects of the shape (the story's
//! "Adjusted 2026-12-07"): one `line` block per line of the text, in
//! order; a line of a hunk has two `text` spans covering it, its marker
//! (`+`, `-` or a space) classed `diff.added.marker`,
//! `diff.removed.marker` or `diff.context.marker`, then its code
//! classed `diff.added`, `diff.removed` or `diff.context` (empty on an
//! empty line); any other line before, between or after hunks
//! (`diff --git`, `index`, `---`, `+++`, `rename from`, `Binary files
//! ... differ`, `\ No newline at end of file`) is one span classed
//! `diff.meta`; an `@@` line one span classed `diff.hunk`.

use pathlamp_git::call::{diff_call, parse_prefix};
use pathlamp_git::diff::{
    Hunk, HunkLine, LineKind, diff_document, diff_document_added, parse, patch_without, sections,
};
use pathlamp_model::{BlockKind, Document, DocumentKind, SpanKind};
use proptest::prelude::*;

/// One modified line in the middle of a five-line file.
const ONE_HUNK: &str = "diff --git a/n.txt b/n.txt
index 0ff3bbb..56e6873 100644
--- a/n.txt
+++ b/n.txt
@@ -1,5 +1,5 @@
 1
-2
+two
 3
 4
 5
";

/// Line 2 and line 18 of a twenty-line file changed, a line added at
/// its end: two hunks, the second with a function-context heading
/// added by hand (git writes one when a line before the hunk looks like
/// a function's start).
const TWO_HUNKS: &str = "diff --git a/n.txt b/n.txt
index 0ff3bbb..56e6873 100644
--- a/n.txt
+++ b/n.txt
@@ -1,5 +1,5 @@
 1
-2
+two
 3
 4
 5
@@ -15,6 +15,7 @@ fn fifteen()
 15
 16
 17
-18
+eighteen
 19
 20
+new
";

/// A binary file changed.
const BINARY: &str = "diff --git a/b.bin b/b.bin
index d5d0b8b..4a27031 100644
Binary files a/b.bin and b/b.bin differ
";

/// A file with no final line feed, its last line changed; and a line
/// of one line, whose `@@` line leaves the length out.
const NO_NEWLINE: &str = "diff --git a/t.txt b/t.txt
index 0a207c0..817f660 100644
--- a/t.txt
+++ b/t.txt
@@ -1,2 +1,2 @@
 a
-b
\\ No newline at end of file
+c
\\ No newline at end of file
";

/// A one-line file changed: git leaves out `,1`.
const ONE_LINE: &str = "diff --git a/o.txt b/o.txt
index 1111111..2222222 100644
--- a/o.txt
+++ b/o.txt
@@ -1 +1 @@
-old
+new
";

/// A renamed file with one line changed (`git diff -M HEAD -- old.rs
/// new.rs`).
const RENAMED: &str = "diff --git a/old.rs b/new.rs
similarity index 90%
rename from old.rs
rename to new.rs
index 1111111..2222222 100644
--- a/old.rs
+++ b/new.rs
@@ -2,3 +2,3 @@ fn a() {}
 fn b() {}
-fn c() {}
+fn cc() {}
 fn d() {}
";

/// A deleted file.
const DELETED: &str = "diff --git a/gone.txt b/gone.txt
deleted file mode 100644
index 1111111..0000000
--- a/gone.txt
+++ /dev/null
@@ -1,2 +0,0 @@
-first
-second
";

fn line(kind: LineKind, text: &str) -> HunkLine {
    HunkLine {
        kind,
        text: text.to_owned(),
    }
}

fn added(text: &str) -> HunkLine {
    line(LineKind::Added, text)
}

fn removed(text: &str) -> HunkLine {
    line(LineKind::Removed, text)
}

fn context(text: &str) -> HunkLine {
    line(LineKind::Context, text)
}

/// The text of block `i`.
fn line_of(doc: &Document, i: usize) -> &str {
    let b = &doc.blocks[i];
    &doc.text.text()[b.source.start.offset..b.source.end.offset]
}

/// Each block's spans as (text, class) pairs.
fn spans_of(doc: &Document) -> Vec<Vec<(String, String)>> {
    doc.blocks
        .iter()
        .map(|block| {
            block
                .spans
                .iter()
                .map(|span| (span.text.clone(), span.class.clone().unwrap_or_default()))
                .collect()
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(t, c)| ((*t).to_owned(), (*c).to_owned()))
        .collect()
}

/// The document's text is `text`; one `line` block per line of it, in
/// order; each block's spans are of kind text and cover it from its
/// first byte to its last with no gap, each span's text the text it
/// covers.
fn assert_covers(doc: &Document, text: &str) {
    assert_eq!(doc.text.text(), text);
    let lines: Vec<&str> = text.split_terminator('\n').collect();
    assert_eq!(doc.blocks.len(), lines.len(), "a block per line");
    for (i, block) in doc.blocks.iter().enumerate() {
        assert_eq!(block.kind, BlockKind::Line);
        assert_eq!(line_of(doc, i), lines[i], "block {i}");
        assert!(!block.spans.is_empty(), "block {i} has spans");
        let mut at = block.source.start.offset;
        for span in &block.spans {
            assert_eq!(span.kind, SpanKind::Text);
            assert_eq!(span.source.start.offset, at, "no gap in block {i}");
            assert_eq!(&doc.text.text()[at..span.source.end.offset], span.text);
            at = span.source.end.offset;
        }
        assert_eq!(at, block.source.end.offset, "block {i} to its last byte");
    }
    let ids: std::collections::HashSet<&str> = doc.blocks.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids.len(), doc.blocks.len(), "a stable id each");
    assert!(doc.blocks.iter().all(|b| !b.id.is_empty()));
}

/// The class of a line's last span: the code's class for a hunk line,
/// `diff.meta` or `diff.hunk` for any other.
fn classes(doc: &Document) -> Vec<String> {
    doc.blocks
        .iter()
        .map(|b| {
            b.spans
                .last()
                .and_then(|s| s.class.clone())
                .unwrap_or_default()
        })
        .collect()
}

fn count(doc: &Document, class: &str) -> usize {
    classes(doc).iter().filter(|c| *c == class).count()
}

// Criterion 3: the pure parser gives each hunk's old and new start and
// length as the `@@` line says, in file order.

#[test]
fn one_hunk_parses_into_its_start_length_and_lines() {
    assert_eq!(
        parse(ONE_HUNK),
        [Hunk {
            old_start: 1,
            old_len: 5,
            new_start: 1,
            new_len: 5,
            lines: vec![
                context("1"),
                removed("2"),
                added("two"),
                context("3"),
                context("4"),
                context("5"),
            ],
        }]
    );
}

#[test]
fn two_hunks_parse_in_file_order_with_the_heading_left_out() {
    let hunks = parse(TWO_HUNKS);
    let positions: Vec<_> = hunks
        .iter()
        .map(|h| (h.old_start, h.old_len, h.new_start, h.new_len))
        .collect();
    assert_eq!(positions, [(1, 5, 1, 5), (15, 6, 15, 7)]);
    assert_eq!(
        hunks[1].lines,
        [
            context("15"),
            context("16"),
            context("17"),
            removed("18"),
            added("eighteen"),
            context("19"),
            context("20"),
            added("new"),
        ]
    );
}

#[test]
fn a_length_git_leaves_out_is_one() {
    assert_eq!(
        parse(ONE_LINE),
        [Hunk {
            old_start: 1,
            old_len: 1,
            new_start: 1,
            new_len: 1,
            lines: vec![removed("old"), added("new")],
        }]
    );
}

#[test]
fn no_newline_at_end_of_file_is_no_line_of_the_hunk() {
    assert_eq!(
        parse(NO_NEWLINE),
        [Hunk {
            old_start: 1,
            old_len: 2,
            new_start: 1,
            new_len: 2,
            lines: vec![context("a"), removed("b"), added("c")],
        }]
    );
}

#[test]
fn a_deleted_file_is_one_hunk_of_removed_lines() {
    assert_eq!(
        parse(DELETED),
        [Hunk {
            old_start: 1,
            old_len: 2,
            new_start: 0,
            new_len: 0,
            lines: vec![removed("first"), removed("second")],
        }]
    );
}

#[test]
fn a_binary_file_has_no_hunk_and_its_section_says_so() {
    assert_eq!(parse(BINARY), []);
    let found = sections(BINARY);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].header,
        [
            "diff --git a/b.bin b/b.bin",
            "index d5d0b8b..4a27031 100644",
            "Binary files a/b.bin and b/b.bin differ",
        ]
    );
    assert_eq!(found[0].hunks, []);
}

#[test]
fn a_rename_is_one_section_with_its_rename_header() {
    let found = sections(RENAMED);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].header.iter().any(|l| l == "rename from old.rs"),
        "{found:?}"
    );
    assert!(
        found[0].header.iter().any(|l| l == "rename to new.rs"),
        "{found:?}"
    );
    assert_eq!(found[0].hunks, parse(RENAMED));
    assert_eq!(
        found[0].hunks[0].lines,
        [
            context("fn b() {}"),
            removed("fn c() {}"),
            added("fn cc() {}"),
            context("fn d() {}"),
        ]
    );
}

#[test]
fn the_output_of_several_files_is_a_section_each_in_order() {
    // As `git show` prints a commit: a header and a message first,
    // which belong to no section.
    let text = format!(
        "commit 0123456789abcdef0123456789abcdef01234567\n\
         tree 89abcdef0123456789abcdef0123456789abcdef\n\
         author Alice <alice@example.com> 1700000000 +0000\n\
         committer Alice <alice@example.com> 1700000000 +0000\n\
         \n    Change two files\n\n{BINARY}{TWO_HUNKS}"
    );
    let found = sections(&text);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].header[0], "diff --git a/b.bin b/b.bin");
    assert_eq!(found[0].hunks, []);
    assert_eq!(found[1].header[0], "diff --git a/n.txt b/n.txt");
    assert_eq!(found[1].header.len(), 4, "{:?}", found[1].header);
    assert_eq!(found[1].hunks, parse(TWO_HUNKS));
    // `parse` gives the hunks of every section, in order.
    assert_eq!(parse(&text), parse(TWO_HUNKS));
}

// Criterion 1, at the builder: the shape of a diff document.

#[test]
fn the_document_of_one_hunk_is_a_line_block_per_diff_line_classed_by_what_it_is() {
    let doc = diff_document("/w/n.txt", ONE_HUNK, &parse(ONE_HUNK));
    assert_eq!(doc.kind, DocumentKind::Diff);
    assert_eq!(doc.id, "git:diff:/w/n.txt");
    assert_covers(&doc, ONE_HUNK);
    let meta = |t: &str| pairs(&[(t, "diff.meta")]);
    assert_eq!(
        spans_of(&doc),
        [
            meta("diff --git a/n.txt b/n.txt"),
            meta("index 0ff3bbb..56e6873 100644"),
            meta("--- a/n.txt"),
            meta("+++ b/n.txt"),
            pairs(&[("@@ -1,5 +1,5 @@", "diff.hunk")]),
            pairs(&[(" ", "diff.context.marker"), ("1", "diff.context")]),
            pairs(&[("-", "diff.removed.marker"), ("2", "diff.removed")]),
            pairs(&[("+", "diff.added.marker"), ("two", "diff.added")]),
            pairs(&[(" ", "diff.context.marker"), ("3", "diff.context")]),
            pairs(&[(" ", "diff.context.marker"), ("4", "diff.context")]),
            pairs(&[(" ", "diff.context.marker"), ("5", "diff.context")]),
        ]
    );
}

#[test]
fn an_empty_line_of_a_hunk_has_its_marker_and_an_empty_code_span() {
    let text = "diff --git a/e.txt b/e.txt\n\
                index 1111111..2222222 100644\n\
                --- a/e.txt\n\
                +++ b/e.txt\n\
                @@ -1,3 +1,4 @@\n \n-\n+\n+x\n a\n";
    let doc = diff_document("/w/e.txt", text, &parse(text));
    assert_covers(&doc, text);
    let spans = spans_of(&doc);
    assert_eq!(
        spans[5],
        pairs(&[(" ", "diff.context.marker"), ("", "diff.context")])
    );
    assert_eq!(
        spans[6],
        pairs(&[("-", "diff.removed.marker"), ("", "diff.removed")])
    );
    assert_eq!(
        spans[7],
        pairs(&[("+", "diff.added.marker"), ("", "diff.added")])
    );
    let code = doc.blocks[7].spans.last().unwrap();
    assert_eq!(code.source.start, code.source.end);
}

#[test]
fn two_hunks_give_two_hunk_blocks_in_file_order() {
    let doc = diff_document("/w/n.txt", TWO_HUNKS, &parse(TWO_HUNKS));
    assert_covers(&doc, TWO_HUNKS);
    let hunks: Vec<&str> = (0..doc.blocks.len())
        .filter(|&i| classes(&doc)[i] == "diff.hunk")
        .map(|i| line_of(&doc, i))
        .collect();
    assert_eq!(hunks, ["@@ -1,5 +1,5 @@", "@@ -15,6 +15,7 @@ fn fifteen()"]);
    assert_eq!(count(&doc, "diff.added"), 3);
    assert_eq!(count(&doc, "diff.removed"), 2);
    assert_eq!(count(&doc, "diff.context"), 9);
}

#[test]
fn no_newline_at_end_of_file_is_a_meta_line() {
    let doc = diff_document("/w/t.txt", NO_NEWLINE, &parse(NO_NEWLINE));
    assert_covers(&doc, NO_NEWLINE);
    let spans = spans_of(&doc);
    let no_newline = pairs(&[("\\ No newline at end of file", "diff.meta")]);
    assert_eq!(spans[7], no_newline);
    assert_eq!(spans[9], no_newline);
    assert_eq!(
        spans[8],
        pairs(&[("+", "diff.added.marker"), ("c", "diff.added")])
    );
}

#[test]
fn a_rename_header_is_meta_and_its_hunk_is_classed() {
    let doc = diff_document("/w/new.rs", RENAMED, &parse(RENAMED));
    assert_covers(&doc, RENAMED);
    assert_eq!(
        classes(&doc),
        [
            "diff.meta",
            "diff.meta",
            "diff.meta",
            "diff.meta",
            "diff.meta",
            "diff.meta",
            "diff.meta",
            "diff.hunk",
            "diff.context",
            "diff.removed",
            "diff.added",
            "diff.context",
        ]
    );
}

// Criterion 4, at the builder: a binary file, a deleted file and a new
// one.

#[test]
fn the_document_of_a_binary_file_has_its_binary_line_and_no_hunk() {
    let doc = diff_document("/w/b.bin", BINARY, &parse(BINARY));
    assert_eq!(doc.kind, DocumentKind::Diff);
    assert_covers(&doc, BINARY);
    let binary: Vec<usize> = (0..doc.blocks.len())
        .filter(|&i| {
            let l = line_of(&doc, i);
            l.starts_with("Binary files ") && l.ends_with(" differ")
        })
        .collect();
    assert_eq!(binary.len(), 1, "one binary line");
    assert_eq!(
        spans_of(&doc)[binary[0]],
        pairs(&[("Binary files a/b.bin and b/b.bin differ", "diff.meta")])
    );
    assert_eq!(count(&doc, "diff.hunk"), 0);
    assert!(classes(&doc).iter().all(|c| c == "diff.meta"));
}

#[test]
fn the_document_of_a_deleted_file_is_one_hunk_of_removed_lines() {
    let doc = diff_document("/w/gone.txt", DELETED, &parse(DELETED));
    assert_covers(&doc, DELETED);
    assert_eq!(count(&doc, "diff.hunk"), 1);
    assert_eq!(count(&doc, "diff.removed"), 2);
    assert_eq!(count(&doc, "diff.added"), 0);
    assert_eq!(count(&doc, "diff.context"), 0);
}

#[test]
fn a_new_file_s_document_is_one_hunk_of_its_lines_added() {
    let file = "fn main() {\n\n    println!(\"hi\");\n}\n";
    let doc = diff_document_added("/w/new.rs", file);
    assert_eq!(doc.kind, DocumentKind::Diff);
    assert_eq!(doc.id, "git:diff:/w/new.rs");
    let text = doc.text.text().to_owned();
    assert_covers(&doc, &text);
    // Its text is a unified diff, which the parser reads as one hunk
    // of the file's lines, added.
    assert_eq!(
        parse(&text),
        [Hunk {
            old_start: 0,
            old_len: 0,
            new_start: 1,
            new_len: 4,
            lines: vec![
                added("fn main() {"),
                added(""),
                added("    println!(\"hi\");"),
                added("}"),
            ],
        }]
    );
    assert_eq!(count(&doc, "diff.hunk"), 1);
    assert_eq!(count(&doc, "diff.removed"), 0);
    assert_eq!(count(&doc, "diff.context"), 0);
    let code: Vec<String> = doc
        .blocks
        .iter()
        .filter(|b| b.spans.last().and_then(|s| s.class.as_deref()) == Some("diff.added"))
        .map(|b| b.spans.last().unwrap().text.clone())
        .collect();
    assert_eq!(code, ["fn main() {", "", "    println!(\"hi\");", "}"]);
    for block in doc.blocks.iter().filter(|b| b.spans.len() == 2) {
        assert_eq!(block.spans[0].text, "+");
        assert_eq!(block.spans[0].class.as_deref(), Some("diff.added.marker"));
    }
}

// A hunk ends after the lines its `@@` line counts: what follows, with
// any marker, is read as a line outside it.

/// `text` read as one file's section; the lines of its one hunk, and
/// the classes of the document's lines after the hunk's last line.
fn hunk_end(text: &str, kept: usize) -> (Vec<HunkLine>, Vec<String>) {
    let hunks = parse(text);
    assert_eq!(hunks.len(), 1, "one hunk");
    let doc = diff_document("/w/n.txt", text, &hunks);
    let all = classes(&doc);
    // Four lines of header (`diff --git`, `---`, `+++`, `@@`) and the
    // hunk's kept lines come first.
    (hunks[0].lines.clone(), all[4 + kept..].to_vec())
}

const FILE_HEADER: &str = "diff --git a/n.txt b/n.txt\n--- a/n.txt\n+++ b/n.txt\n";
const EXTRA: &str = "-extra\n+extra\n extra\n\n";

fn assert_ends_after(counted: &str, kept: Vec<HunkLine>) {
    let text = format!("{FILE_HEADER}{counted}{EXTRA}");
    let (lines, after) = hunk_end(&text, kept.len());
    assert_eq!(lines, kept);
    assert_eq!(after, ["diff.meta"; 4]);
}

#[test]
fn a_hunk_of_added_lines_ends_after_its_new_length() {
    assert_ends_after("@@ -0,0 +1,2 @@\n+a\n+b\n", vec![added("a"), added("b")]);
}

#[test]
fn a_hunk_of_removed_lines_ends_after_its_old_length() {
    assert_ends_after(
        "@@ -1,2 +0,0 @@\n-a\n-b\n",
        vec![removed("a"), removed("b")],
    );
}

#[test]
fn a_hunk_of_context_ends_after_its_length() {
    assert_ends_after(
        "@@ -1,2 +1,2 @@\n a\n b\n",
        vec![context("a"), context("b")],
    );
}

#[test]
fn a_mixed_hunk_ends_after_both_lengths() {
    assert_ends_after(
        "@@ -1,2 +1,2 @@\n-a\n+b\n c\n",
        vec![removed("a"), added("b"), context("c")],
    );
}

#[test]
fn the_next_files_header_lines_do_not_join_a_finished_hunk() {
    let text = format!("{FILE_HEADER}@@ -1 +1 @@\n-a\n+b\n--- a/m.txt\n+++ b/m.txt\n");
    assert_eq!(parse(&text)[0].lines, [removed("a"), added("b")]);
}

#[test]
fn an_added_line_after_the_new_side_is_used_up_ends_the_hunk() {
    // Old side has a line left, the new side none.
    let text = format!("{FILE_HEADER}@@ -1,2 +0,0 @@\n-a\n+x\n-b\n");
    assert_eq!(parse(&text)[0].lines, [removed("a")]);
    let doc = diff_document("/w/n.txt", &text, &parse(&text));
    assert_eq!(classes(&doc)[5..], ["diff.meta", "diff.meta"]);
}

#[test]
fn a_removed_line_after_the_old_side_is_used_up_ends_the_hunk() {
    let text = format!("{FILE_HEADER}@@ -0,0 +1,2 @@\n+a\n-x\n+b\n");
    assert_eq!(parse(&text)[0].lines, [added("a")]);
}

#[test]
fn a_context_line_after_one_side_is_used_up_ends_the_hunk() {
    let both = [removed("a"), added("b")];
    // The new side is used up, the old has a line left.
    let text = format!("{FILE_HEADER}@@ -1,2 +1 @@\n-a\n+b\n c\n");
    assert_eq!(parse(&text)[0].lines, both);
    // The old side is used up, the new has a line left.
    let text = format!("{FILE_HEADER}@@ -1 +1,2 @@\n-a\n+b\n c\n");
    assert_eq!(parse(&text)[0].lines, both);
    // An empty line is a context line too, and ends it the same way.
    let text = format!("{FILE_HEADER}@@ -1,2 +1 @@\n-a\n+b\n\n");
    assert_eq!(parse(&text)[0].lines, both);
    let text = format!("{FILE_HEADER}@@ -1 +1,2 @@\n-a\n+b\n\n");
    assert_eq!(parse(&text)[0].lines, both);
}

#[test]
fn a_backslash_line_before_the_first_hunk_belongs_to_the_header() {
    let text = "diff --git a/x b/x\n\\ odd\n--- a/x\n";
    let sections = sections(text);
    assert_eq!(
        sections[0].header,
        ["diff --git a/x b/x", "\\ odd", "--- a/x"]
    );
}

// The text a new file's document has, byte for byte.

#[test]
fn a_new_file_with_a_final_newline_has_no_no_newline_line() {
    let doc = diff_document_added("/w/a.txt", "a\nb\n");
    assert_eq!(
        doc.text.text(),
        "diff --git a/a.txt b/a.txt\n--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1,2 @@\n+a\n+b\n"
    );
}

#[test]
fn a_new_file_without_a_final_newline_has_git_s_no_newline_line() {
    let doc = diff_document_added("/w/a.txt", "a\nb");
    assert_eq!(
        doc.text.text(),
        "diff --git a/a.txt b/a.txt\n--- /dev/null\n+++ b/a.txt\n@@ -0,0 +1,2 @@\n+a\n+b\n\\ No newline at end of file\n"
    );
}

// The call: `diff --no-color --no-ext-diff --no-textconv
// --ignore-submodules=dirty -M --patch-with-raw -z HEAD --` and the path,
// which has git name the files before the patch, or the old and the
// new path of a rename.

#[test]
fn diff_call_diffs_head_against_the_work_tree_for_the_one_path() {
    assert_eq!(
        diff_call("src/main.rs", None).args,
        [
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
            "-M",
            "--patch-with-raw",
            "-z",
            "HEAD",
            "--",
            "src/main.rs",
        ]
    );
}

#[test]
fn diff_call_of_a_rename_names_the_old_path_then_the_new() {
    assert_eq!(
        diff_call("new.rs", Some("old.rs")).args,
        [
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=dirty",
            "-M",
            "--patch-with-raw",
            "-z",
            "HEAD",
            "--",
            "old.rs",
            "new.rs",
        ]
    );
}

#[test]
fn a_path_that_looks_like_an_option_comes_after_the_double_dash() {
    let call = diff_call("-p", Some("--output=x"));
    let dash = call.args.iter().position(|a| a == "--");
    assert_eq!(dash, Some(call.args.len() - 3), "{:?}", call.args);
}

// Criterion 7: for any generated hunk list, formatted as a unified
// diff, the parser returns the same hunks, and the document's
// `diff.hunk` blocks are as many as the hunks.

/// The text of a hunk line: ordinary characters, an ESC byte, and
/// texts that would look like a header or an `@@` line if a parser went
/// by anything but the marker and the counts.
fn line_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z0-9 +@{}();\t\x1b\"é山\\\\-]{0,12}",
        Just("-- a/f".to_owned()),
        Just("++ b/f".to_owned()),
        Just("@ -1 +1 @@".to_owned()),
        Just("diff --git a/x b/x".to_owned()),
        Just("\\ No newline at end of file".to_owned()),
        Just(String::new()),
    ]
}

fn hunk_line() -> impl Strategy<Value = HunkLine> {
    (
        prop_oneof![
            Just(LineKind::Added),
            Just(LineKind::Removed),
            Just(LineKind::Context)
        ],
        line_text(),
    )
        .prop_map(|(kind, text)| HunkLine { kind, text })
}

/// Hunks with their lines, in file order, each `gap` lines after the
/// one before; whether each `@@` line writes a length of one out; and
/// a heading after each `@@`.
fn hunks() -> impl Strategy<Value = (Vec<Hunk>, Vec<bool>, Vec<String>)> {
    prop::collection::vec(
        (
            prop::collection::vec(hunk_line(), 1..8),
            1usize..20,
            any::<bool>(),
            prop_oneof![Just(String::new()), "[a-z (){}]{1,10}"],
        ),
        0..6,
    )
    .prop_map(|generated| {
        let (mut old, mut new) = (0usize, 0usize);
        let mut hunks = Vec::new();
        let mut explicit = Vec::new();
        let mut headings = Vec::new();
        for (lines, gap, one, heading) in generated {
            let old_len = lines.iter().filter(|l| l.kind != LineKind::Added).count();
            let new_len = lines.iter().filter(|l| l.kind != LineKind::Removed).count();
            old += gap;
            new += gap;
            hunks.push(Hunk {
                old_start: old,
                old_len,
                new_start: new,
                new_len,
                lines,
            });
            old += old_len;
            new += new_len;
            explicit.push(one);
            headings.push(heading);
        }
        (hunks, explicit, headings)
    })
}

/// `hunks` as git prints them for one file, with the file's header
/// first; `no_newline` ends the last hunk with git's `\ No newline at
/// end of file`.
fn format(hunks: &[Hunk], explicit: &[bool], headings: &[String], no_newline: bool) -> String {
    let range = |start: usize, len: usize, explicit: bool| {
        if len == 1 && !explicit {
            format!("{start}")
        } else {
            format!("{start},{len}")
        }
    };
    let mut text =
        String::from("diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n");
    for (i, hunk) in hunks.iter().enumerate() {
        let heading = if headings[i].is_empty() {
            String::new()
        } else {
            format!(" {}", headings[i])
        };
        text.push_str(&format!(
            "@@ -{} +{} @@{heading}\n",
            range(hunk.old_start, hunk.old_len, explicit[i]),
            range(hunk.new_start, hunk.new_len, explicit[i]),
        ));
        for line in &hunk.lines {
            let marker = match line.kind {
                LineKind::Added => '+',
                LineKind::Removed => '-',
                LineKind::Context => ' ',
            };
            text.push(marker);
            text.push_str(&line.text);
            text.push('\n');
        }
    }
    if no_newline && !hunks.is_empty() {
        text.push_str("\\ No newline at end of file\n");
    }
    text
}

proptest! {
    #[test]
    fn a_formatted_hunk_list_parses_back_and_gives_a_hunk_block_each(
        (hunks, explicit, headings) in hunks(),
        no_newline in any::<bool>(),
    ) {
        let text = format(&hunks, &explicit, &headings, no_newline);
        let parsed = parse(&text);
        prop_assert_eq!(&parsed, &hunks);

        let doc = diff_document("/w/f", &text, &parsed);
        prop_assert_eq!(doc.blocks.len(), text.lines().count());
        prop_assert_eq!(count(&doc, "diff.hunk"), hunks.len());
        let of = |kind: LineKind| {
            hunks
                .iter()
                .flat_map(|h| &h.lines)
                .filter(|l| l.kind == kind)
                .count()
        };
        prop_assert_eq!(count(&doc, "diff.added"), of(LineKind::Added));
        prop_assert_eq!(count(&doc, "diff.removed"), of(LineKind::Removed));
        prop_assert_eq!(count(&doc, "diff.context"), of(LineKind::Context));
        prop_assert_eq!(
            count(&doc, "diff.meta"),
            4 + usize::from(no_newline && !hunks.is_empty())
        );
        // Each hunk line's code span is the line's text.
        let code: Vec<String> = doc
            .blocks
            .iter()
            .filter(|b| b.spans.len() == 2)
            .map(|b| b.spans[1].text.clone())
            .collect();
        let expected: Vec<String> = hunks
            .iter()
            .flat_map(|h| h.lines.iter().map(|l| l.text.clone()))
            .collect();
        prop_assert_eq!(code, expected);
    }
}

/// One raw entry of git's answer: the status and the path, or the old
/// and the new one.
fn entry(status: &str, paths: &[&[u8]]) -> Vec<u8> {
    let mut entry = format!(":100644 100644 1111111 0000000 {status}\0").into_bytes();
    for path in paths {
        entry.extend_from_slice(path);
        entry.push(0);
    }
    entry
}

/// git's answer of `entries` and the sections of `patch`.
fn answer(entries: &[Vec<u8>], patch: &[&str]) -> Vec<u8> {
    let mut answer = entries.concat();
    answer.push(0);
    answer.extend_from_slice(patch.concat().as_bytes());
    answer
}

/// The patch of `answer` without the sections of the files `others`.
fn without(answer: &[u8], others: &[&[u8]]) -> String {
    let patch = patch_without(answer, |changed| others.contains(&changed.path));
    String::from_utf8_lossy(&patch).into_owned()
}

const MINE: &str = "diff --git a/new b/new\n@@ -1 +1 @@\n-a\n+diff --git a/x b/x\n";
const OTHER: &str = "diff --git a/o b/o\nnew file mode 100644\n";

#[test]
fn sections_are_told_apart_by_the_order_of_the_entries() {
    // A binary file, a submodule, a conflict's two forms and a rename
    // that git names by its new path.
    let others = [
        "diff --git a/b b/b\nBinary files a/b and b/b differ\n",
        "diff --git a/s b/s\n@@ -0,0 +1 @@\n+Subproject commit 1\n",
        "diff --cc c\n",
        "* Unmerged path u\n",
        "diff --git a/f b/g\nrename from f\nrename to g\n",
    ];
    let entries = [
        entry("M", &[b"b"]),
        entry("A", &[b"s"]),
        entry("M", &[b"c"]),
        entry("U", &[b"u"]),
        entry("M", &[b"new"]),
        entry("R090", &[b"f", b"g"]),
    ];
    let mut patch = others[..4].to_vec();
    patch.extend([MINE, others[4]]);
    let names: [&[u8]; 5] = [b"b", b"s", b"c", b"u", b"g"];
    assert_eq!(without(&answer(&entries, &patch), &names), MINE);
}

#[test]
fn a_change_of_the_type_is_one_entry_and_two_sections() {
    let gone = "diff --git a/t b/t\ndeleted file mode 100644\n";
    let made = "diff --git a/t b/t\nnew file mode 120000\n";
    let given = answer(
        &[entry("T", &[b"t"]), entry("M", &[b"new"])],
        &[gone, made, MINE],
    );
    assert_eq!(without(&given, &[b"t"]), MINE);
    assert_eq!(without(&given, &[b"new"]), format!("{gone}{made}"));
}

#[test]
fn a_name_that_is_not_text_is_compared_by_its_bytes() {
    let given = answer(
        &[entry("A", &[b"o\xff\n"]), entry("M", &[b"new"])],
        &[OTHER, MINE],
    );
    assert_eq!(without(&given, &[b"o\xff\n"]), MINE);
}

#[test]
fn entries_and_sections_that_do_not_match_up_keep_everything() {
    // git lists a file of which only the time is another, without a
    // section.
    let entries = [entry("M", &[b"o"]), entry("M", &[b"new"])];
    assert_eq!(without(&answer(&entries, &[MINE]), &[b"o"]), MINE);
    let more = answer(&[entry("M", &[b"o"])], &[OTHER, MINE]);
    assert_eq!(without(&more, &[b"o"]), format!("{OTHER}{MINE}"));
}

#[test]
fn an_answer_with_no_change_or_cut_in_its_entries_has_no_patch() {
    assert_eq!(without(b"", &[]), "");
    let cut = &entry("M", &[b"new"])[..20];
    assert_eq!(without(cut, &[]), "");
}

#[test]
fn the_prefix_is_read_only_of_a_directory_in_the_work_tree() {
    assert_eq!(parse_prefix(b"true\n\n"), Some(&b""[..]));
    assert_eq!(parse_prefix(b"true\na\nb/\n"), Some(&b"a\nb/"[..]));
    assert_eq!(parse_prefix(b"false\n\n"), None);
}
