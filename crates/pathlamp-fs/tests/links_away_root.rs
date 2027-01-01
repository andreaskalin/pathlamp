//! Where the project of a path is, when a link that leads away is at the
//! path itself: what is behind the link is not asked. By Windows' rules for
//! paths, on a Unix system, where such a link leads to what is beside it.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use links_away::{Place, Watched, link_to, link_to_share};
use pathlamp_fs::project_root_in;

fn root_of(path: &Path, fallback: &Path) -> std::path::PathBuf {
    project_root_in(&Arc::new(Watched::default()).sight(), path, fallback)
}

#[test]
fn a_path_that_leads_away_is_in_the_project_around_it() {
    let place = Place::new();
    place.directory("p/.git");
    let link = place.dir.join("p/a.md");
    fs::create_dir_all(link_to_share(&link).join(".git")).unwrap();
    assert_eq!(root_of(&link, &place.dir), place.dir.join("p"));
}

#[test]
fn guard_a_link_that_stays_to_a_project_is_that_project() {
    let place = Place::new();
    place.directory("p/.git");
    place.directory("real/.git");
    let link = place.dir.join("p/near");
    link_to(&link, "../real");
    assert_eq!(root_of(&link, &place.dir), link);
}
