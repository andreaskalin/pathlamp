//! What a job makes is shown also when the job ends while another
//! document than the area's is current (release 2,
//! toc-blank-after-dir-pane): the directory's listing, while the pane has
//! the focus. It lost the outline of a source or JSON file, and the
//! implicit links of a markdown file. See `toc_held_common`; the cases
//! that are right today are in `toc_blank_after_dir_pane_guards.rs`.

mod toc_held_common;

use toc_held_common::*;

#[test]
fn json_outline_after_pane_close() {
    kept(Made::JsonOutline, Away::PaneThenClose);
}

#[test]
fn json_outline_after_pane_focus() {
    kept(Made::JsonOutline, Away::PaneThenFocus);
}

#[test]
fn json_outline_after_doc_open_from_the_pane() {
    kept(Made::JsonOutline, Away::PaneThenOpen);
}

#[test]
fn json_outline_after_back_from_the_pane() {
    kept(Made::JsonOutline, Away::PaneThenBack);
}

#[test]
fn json_outline_after_contents_opened_after_the_pane() {
    kept(Made::JsonOutline, Away::PaneThenToc);
}

#[test]
fn code_outline_after_pane_close() {
    kept(Made::CodeOutline, Away::PaneThenClose);
}

#[test]
fn code_outline_after_pane_focus() {
    kept(Made::CodeOutline, Away::PaneThenFocus);
}

#[test]
fn code_outline_after_doc_open_from_the_pane() {
    kept(Made::CodeOutline, Away::PaneThenOpen);
}

#[test]
fn code_outline_after_back_from_the_pane() {
    kept(Made::CodeOutline, Away::PaneThenBack);
}

#[test]
fn code_outline_after_contents_opened_after_the_pane() {
    kept(Made::CodeOutline, Away::PaneThenToc);
}

#[test]
fn code_outline_without_colour_after_pane_close() {
    kept(Made::PlainCodeOutline, Away::PaneThenClose);
}

#[test]
fn code_outline_without_colour_after_pane_focus() {
    kept(Made::PlainCodeOutline, Away::PaneThenFocus);
}

#[test]
fn code_outline_without_colour_after_doc_open_from_the_pane() {
    kept(Made::PlainCodeOutline, Away::PaneThenOpen);
}

#[test]
fn code_outline_without_colour_after_back_from_the_pane() {
    kept(Made::PlainCodeOutline, Away::PaneThenBack);
}

#[test]
fn code_outline_without_colour_after_contents_opened_after_the_pane() {
    kept(Made::PlainCodeOutline, Away::PaneThenToc);
}

#[test]
fn implicit_links_after_pane_close() {
    kept(Made::Links, Away::PaneThenClose);
}

#[test]
fn implicit_links_after_pane_focus() {
    kept(Made::Links, Away::PaneThenFocus);
}

#[test]
fn implicit_links_after_doc_open_from_the_pane() {
    kept(Made::Links, Away::PaneThenOpen);
}

#[test]
fn implicit_links_after_back_from_the_pane() {
    kept(Made::Links, Away::PaneThenBack);
}
