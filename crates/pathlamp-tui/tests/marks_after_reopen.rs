//! The change marks of a file closed and opened again are those of the
//! text shown (release 2, marks-after-reopen): with and without a reload
//! before it was closed, with and without a change on disk before it is
//! come back to, by `doc.open`, `nav.back`, behind the directory pane,
//! in several requests and in one. See `marks_reopen_common` for what
//! each test does; the cases that are right today are in
//! `marks_after_reopen_guards.rs`.

#![cfg(unix)]

mod marks_reopen_common;

use marks_reopen_common::*;

#[test]
fn as_opened_changed_on_disk_doc_open_in_several_requests() {
    reopened(false, true, Way::Open, Requests::Several);
}

#[test]
fn as_opened_changed_on_disk_doc_open_in_one_request() {
    reopened(false, true, Way::Open, Requests::One);
}

#[test]
fn as_opened_changed_on_disk_doc_open_behind_the_pane_in_several_requests() {
    reopened(false, true, Way::PaneOpen, Requests::Several);
}

#[test]
fn as_opened_changed_on_disk_doc_open_behind_the_pane_in_one_request() {
    reopened(false, true, Way::PaneOpen, Requests::One);
}

#[test]
fn as_opened_changed_on_disk_pane_close_in_several_requests() {
    reopened(false, true, Way::PaneClose, Requests::Several);
}

#[test]
fn as_opened_changed_on_disk_pane_close_in_one_request() {
    reopened(false, true, Way::PaneClose, Requests::One);
}

#[test]
fn as_opened_changed_on_disk_nav_back_in_several_requests() {
    reopened(false, true, Way::Back, Requests::Several);
}

#[test]
fn as_opened_changed_on_disk_nav_back_in_one_request() {
    reopened(false, true, Way::Back, Requests::One);
}

#[test]
fn reloaded_unchanged_doc_open_in_several_requests() {
    reopened(true, false, Way::Open, Requests::Several);
}

#[test]
fn reloaded_unchanged_doc_open_in_one_request() {
    reopened(true, false, Way::Open, Requests::One);
}

#[test]
fn reloaded_unchanged_doc_open_behind_the_pane_in_several_requests() {
    reopened(true, false, Way::PaneOpen, Requests::Several);
}

#[test]
fn reloaded_unchanged_doc_open_behind_the_pane_in_one_request() {
    reopened(true, false, Way::PaneOpen, Requests::One);
}

#[test]
fn reloaded_unchanged_pane_close_in_several_requests() {
    reopened(true, false, Way::PaneClose, Requests::Several);
}

#[test]
fn reloaded_unchanged_pane_close_in_one_request() {
    reopened(true, false, Way::PaneClose, Requests::One);
}

#[test]
fn reloaded_unchanged_nav_back_in_several_requests() {
    reopened(true, false, Way::Back, Requests::Several);
}

#[test]
fn reloaded_unchanged_nav_back_in_one_request() {
    reopened(true, false, Way::Back, Requests::One);
}

#[test]
fn reloaded_changed_on_disk_doc_open_in_several_requests() {
    reopened(true, true, Way::Open, Requests::Several);
}

#[test]
fn reloaded_changed_on_disk_doc_open_in_one_request() {
    reopened(true, true, Way::Open, Requests::One);
}

#[test]
fn reloaded_changed_on_disk_doc_open_behind_the_pane_in_several_requests() {
    reopened(true, true, Way::PaneOpen, Requests::Several);
}

#[test]
fn reloaded_changed_on_disk_doc_open_behind_the_pane_in_one_request() {
    reopened(true, true, Way::PaneOpen, Requests::One);
}

#[test]
fn reloaded_changed_on_disk_pane_close_in_several_requests() {
    reopened(true, true, Way::PaneClose, Requests::Several);
}

#[test]
fn reloaded_changed_on_disk_pane_close_in_one_request() {
    reopened(true, true, Way::PaneClose, Requests::One);
}

#[test]
fn reloaded_changed_on_disk_nav_back_in_several_requests() {
    reopened(true, true, Way::Back, Requests::Several);
}

#[test]
fn reloaded_changed_on_disk_nav_back_in_one_request() {
    reopened(true, true, Way::Back, Requests::One);
}
