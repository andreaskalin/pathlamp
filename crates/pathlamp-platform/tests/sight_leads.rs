//! A [`Sight`] tells from the real disk where a path leads, and gives the
//! canonical path of none that leads away: asking for that is the look that
//! contacts a server. By Windows' rules for paths, on a Unix system.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::sync::Arc;

use links_away::{Place, Watched, link_to, link_to_share};
use pathlamp_platform::links::{Leads, Why};
use pathlamp_platform::os::Os;
use pathlamp_platform::sight::Sight;

#[test]
fn a_link_on_the_disk_leads_where_it_says() {
    let place = Place::new();
    place.write("real/x.md", "x\n");
    let (l, m, w) = (
        place.dir.join("l"),
        place.dir.join("m"),
        place.dir.join("w"),
    );
    place.write(link_to_share(&l).join("x.md"), "x\n");
    link_to(&m, "l");
    link_to(&place.dir.join("near"), "real");
    link_to(&w, "real");
    let watched = Arc::new(Watched::new(&[&l, &m]).with_unreadable(&w));
    let sight = watched.sight();
    let leads = |name: &str| sight.leads(&place.dir.join(name), &place.dir);
    assert_eq!(leads("l/x.md"), Leads::Away(Why::Elsewhere));
    assert_eq!(leads("m/x.md"), Leads::Away(Why::Elsewhere));
    assert_eq!(leads("w/x.md"), Leads::Away(Why::Untold));
    assert_eq!(leads("near/x.md"), Leads::Here);
    assert_eq!(leads("near/none.md"), Leads::Nowhere);
    watched.assert_no_contact("leads");
}

#[test]
fn no_canonical_path_is_asked_for_of_what_leads_away() {
    let place = Place::new();
    let l = place.dir.join("l");
    place.write(link_to_share(&l).join("x.md"), "x\n");
    let watched = Arc::new(Watched::new(&[&l]));
    let found = watched.sight().canonical_under(&place.dir, &l.join("x.md"));
    assert_eq!(found, None);
    watched.assert_no_contact("canonical_under");
}
