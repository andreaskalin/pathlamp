//! Guards of toc-blank-after-dir-pane: what is right today and has to
//! stay so. A job that ends while the area shows the help, another file,
//! a listing or a results list, or after the reader is back; token
//! colours and formatted JSON also behind the directory pane; and
//! `pane.open` and `pane.close` of the pane in one request.

mod toc_held_common;

use serde_json::json;
use toc_held_common::*;

#[test]
fn json_outline_after_a_listing() {
    kept(Made::JsonOutline, Away::Listing);
}

#[test]
fn json_outline_after_the_help() {
    kept(Made::JsonOutline, Away::Help);
}

#[test]
fn json_outline_after_another_file() {
    kept(Made::JsonOutline, Away::OtherFile);
}

#[test]
fn json_outline_after_a_results_list() {
    kept(Made::JsonOutline, Away::Results);
}

#[test]
fn json_outline_ends_after_pane_close() {
    ends_after_the_return(Made::JsonOutline, Away::PaneThenClose);
}

#[test]
fn code_outline_after_a_listing() {
    kept(Made::CodeOutline, Away::Listing);
}

#[test]
fn code_outline_after_the_help() {
    kept(Made::CodeOutline, Away::Help);
}

#[test]
fn code_outline_after_another_file() {
    kept(Made::CodeOutline, Away::OtherFile);
}

#[test]
fn code_outline_after_a_results_list() {
    kept(Made::CodeOutline, Away::Results);
}

#[test]
fn code_outline_ends_after_pane_close() {
    ends_after_the_return(Made::CodeOutline, Away::PaneThenClose);
}

#[test]
fn code_outline_without_colour_after_a_listing() {
    kept(Made::PlainCodeOutline, Away::Listing);
}

#[test]
fn code_outline_without_colour_after_the_help() {
    kept(Made::PlainCodeOutline, Away::Help);
}

#[test]
fn code_outline_without_colour_after_another_file() {
    kept(Made::PlainCodeOutline, Away::OtherFile);
}

#[test]
fn code_outline_without_colour_after_a_results_list() {
    kept(Made::PlainCodeOutline, Away::Results);
}

#[test]
fn code_outline_without_colour_ends_after_pane_close() {
    ends_after_the_return(Made::PlainCodeOutline, Away::PaneThenClose);
}

#[test]
fn markdown_outline_after_pane_close() {
    kept(Made::MarkdownOutline, Away::PaneThenClose);
}

#[test]
fn markdown_outline_after_pane_focus() {
    kept(Made::MarkdownOutline, Away::PaneThenFocus);
}

#[test]
fn markdown_outline_after_doc_open_from_the_pane() {
    kept(Made::MarkdownOutline, Away::PaneThenOpen);
}

#[test]
fn markdown_outline_after_back_from_the_pane() {
    kept(Made::MarkdownOutline, Away::PaneThenBack);
}

#[test]
fn markdown_outline_after_contents_opened_after_the_pane() {
    kept(Made::MarkdownOutline, Away::PaneThenToc);
}

#[test]
fn markdown_outline_after_a_listing() {
    kept(Made::MarkdownOutline, Away::Listing);
}

#[test]
fn markdown_outline_after_the_help() {
    kept(Made::MarkdownOutline, Away::Help);
}

#[test]
fn markdown_outline_after_another_file() {
    kept(Made::MarkdownOutline, Away::OtherFile);
}

#[test]
fn markdown_outline_after_a_results_list() {
    kept(Made::MarkdownOutline, Away::Results);
}

#[test]
fn markdown_outline_ends_after_pane_close() {
    ends_after_the_return(Made::MarkdownOutline, Away::PaneThenClose);
}

#[test]
fn token_colours_after_pane_close() {
    kept(Made::Colours, Away::PaneThenClose);
}

#[test]
fn token_colours_after_pane_focus() {
    kept(Made::Colours, Away::PaneThenFocus);
}

#[test]
fn token_colours_after_doc_open_from_the_pane() {
    kept(Made::Colours, Away::PaneThenOpen);
}

#[test]
fn token_colours_after_back_from_the_pane() {
    kept(Made::Colours, Away::PaneThenBack);
}

#[test]
fn token_colours_after_a_listing() {
    kept(Made::Colours, Away::Listing);
}

#[test]
fn token_colours_after_the_help() {
    kept(Made::Colours, Away::Help);
}

#[test]
fn token_colours_after_another_file() {
    kept(Made::Colours, Away::OtherFile);
}

#[test]
fn token_colours_after_a_results_list() {
    kept(Made::Colours, Away::Results);
}

#[test]
fn token_colours_ends_after_pane_close() {
    ends_after_the_return(Made::Colours, Away::PaneThenClose);
}

#[test]
fn implicit_links_after_a_listing() {
    kept(Made::Links, Away::Listing);
}

#[test]
fn implicit_links_after_the_help() {
    kept(Made::Links, Away::Help);
}

#[test]
fn implicit_links_after_another_file() {
    kept(Made::Links, Away::OtherFile);
}

#[test]
fn implicit_links_after_a_results_list() {
    kept(Made::Links, Away::Results);
}

#[test]
fn implicit_links_ends_after_pane_close() {
    ends_after_the_return(Made::Links, Away::PaneThenClose);
}

#[test]
fn formatted_json_after_pane_close() {
    kept(Made::Rows, Away::PaneThenClose);
}

#[test]
fn formatted_json_after_pane_focus() {
    kept(Made::Rows, Away::PaneThenFocus);
}

#[test]
fn formatted_json_after_doc_open_from_the_pane() {
    kept(Made::Rows, Away::PaneThenOpen);
}

#[test]
fn formatted_json_after_back_from_the_pane() {
    kept(Made::Rows, Away::PaneThenBack);
}

#[test]
fn formatted_json_after_a_listing() {
    kept(Made::Rows, Away::Listing);
}

#[test]
fn formatted_json_after_the_help() {
    kept(Made::Rows, Away::Help);
}

#[test]
fn formatted_json_after_another_file() {
    kept(Made::Rows, Away::OtherFile);
}

#[test]
fn formatted_json_after_a_results_list() {
    kept(Made::Rows, Away::Results);
}

#[test]
fn formatted_json_ends_after_pane_close() {
    ends_after_the_return(Made::Rows, Away::PaneThenClose);
}

#[test]
fn the_directory_pane_opened_and_closed_in_one_request_leaves_session_and_view() {
    for focused in [false, true] {
        let mut f = held(Made::MarkdownOutline);
        f.ok("view.goto", json!({"target": "line", "value": 5}));
        let session = f.ok("session.info", json!({}));
        let cursor = f.ok("view.cursor", json!({}));
        let shown = rows(&mut f.view);
        let open = ("pane.open", json!({"name": "dir"}));
        let focus = ("pane.focus", json!({"name": "dir"}));
        let close = ("pane.close", json!({"name": "dir"}));
        let commands = if focused {
            vec![open, focus, close]
        } else {
            vec![open, close]
        };
        batch(&mut f.view, &commands);
        let after = f.ok("session.info", json!({}));
        assert_eq!(after["current"], session["current"], "focused: {focused}");
        assert_eq!(after["location"], session["location"], "focused: {focused}");
        assert_eq!(f.ok("view.cursor", json!({})), cursor);
        assert_eq!(rows(&mut f.view), shown);
        // `j` moves in the document.
        f.ok("keys.feed", json!({"keys": "j"}));
        let moved = f.ok("view.cursor", json!({}));
        assert!(
            moved["line"].as_u64() > cursor["line"].as_u64(),
            "{moved} after {cursor}"
        );
    }
}
