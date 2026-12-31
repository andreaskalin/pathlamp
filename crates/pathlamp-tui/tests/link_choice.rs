//! The choice of a link made with `view.goto target=link`: what ends it
//! and what leaves it, by the commands.

mod less_links_common;
mod no_watch;

use less_links_common::*;
use serde_json::json;

/// `view.follow` finds nothing chosen: it has nothing to follow in a
/// document.
#[track_caller]
fn none_chosen(view: &mut pathlamp_tui::EventLoop) {
    let error = dispatch(view, "view.follow", json!({})).expect_err("no link is chosen");
    assert_eq!(error["data"]["kind"], "view.no_link", "{error}");
}

#[test]
fn clear_link_ends_the_choice_and_is_no_error_without_one() {
    let (mut view, _tmp) = less(THREE);
    ok(&mut view, "view.clear_link", json!({}));
    select_link(&mut view);
    ok(&mut view, "view.clear_link", json!({}));
    none_chosen(&mut view);
}
