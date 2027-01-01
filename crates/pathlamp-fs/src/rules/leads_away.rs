//! An ignore file that leads to another server is left out, and the
//! reader is told: the look that would find it is the one that contacts the
//! server. By Windows' rules for paths, on a Unix system, where such a link
//! leads to what is beside it.
#![cfg(unix)]

#[path = "../../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use pathlamp_platform::links::Why;
use pathlamp_platform::regular::{Patience, Refusal};

use super::{Decision, Rules};
use crate::left_out::SettingsFiles;
use crate::{LeftOut, Untold};
use links_away::{Place, Watched, link_to, link_to_share};

/// What the rules of the project at `root`, seen as `watched` does, say of
/// its directory `sub/out`, and the files that were left out for it.
fn said(root: &Path, watched: Watched) -> (Option<Decision>, Vec<LeftOut>) {
    let mut untold = Untold::new();
    let files = SettingsFiles::ignore_files(Patience::default());
    let files = files.in_sight(Arc::new(watched).sight());
    let mut rules = Rules::of(root, files);
    assert_eq!(rules.decide(&root.join("sub"), 1, true), None);
    let decision = rules.decide(&root.join("sub").join("out"), 2, true);
    let mut told = untold.take();
    told.retain(|file| file.path.starts_with(root));
    (decision, told)
}

/// The ignore files of a project, by the directories that they are in.
const FILES: [&str; 5] = [
    ".gitignore",
    ".ignore",
    "sub/.gitignore",
    "sub/.ignore",
    ".git/info/exclude",
];

fn project() -> Place {
    let place = Place::new();
    place.directory("sub/out");
    place.directory(".git/info");
    place
}

fn left_out(place: &Place, file: &str, why: Why) -> Vec<LeftOut> {
    let why = Refusal::LeadsAway(why);
    let path = place.dir.join(file);
    vec![LeftOut { path, why }]
}

#[test]
fn an_ignore_file_that_leads_away_is_left_out_and_told() {
    for file in FILES {
        let place = project();
        let leads_to = link_to_share(&place.dir.join(file));
        fs::write(leads_to, "out\n").unwrap();
        let (decision, told) = said(&place.dir, Watched::default());
        assert_eq!(decision, None, "{file}");
        assert_eq!(told, left_out(&place, file, Why::Elsewhere), "{file}");
    }
}

/// The file that is told of has the path in the project: to find the real
/// one is to look behind the link.
#[test]
fn nothing_is_read_in_a_git_that_leads_away() {
    let exclude = ".git/info/exclude";
    for link in [".git", ".git/info"] {
        let place = Place::new();
        place.directory("sub/out");
        let link = place.dir.join(link);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let leads_to = link_to_share(&link);
        let below = Path::new(exclude);
        let below = place
            .dir
            .join(below)
            .strip_prefix(&link)
            .unwrap()
            .to_owned();
        place.write(leads_to.join(below), "out\n");
        let (decision, told) = said(&place.dir, Watched::default());
        assert_eq!(decision, None, "{}", link.display());
        assert_eq!(told, left_out(&place, exclude, Why::Elsewhere));
    }
}

#[test]
fn an_ignore_file_that_is_a_link_nobody_can_read_is_told_apart() {
    let place = project();
    place.write("real", "out\n");
    let link = place.dir.join(".gitignore");
    link_to(&link, "real");
    let (decision, told) = said(&place.dir, Watched::default().with_unreadable(&link));
    assert_eq!(decision, None);
    assert_eq!(told, left_out(&place, ".gitignore", Why::Untold));
}

#[test]
fn guard_an_ignore_file_that_stays_holds() {
    for file in FILES {
        let place = project();
        let real = place.write("real", "out\n");
        link_to(&place.dir.join(file), real);
        let (decision, told) = said(&place.dir, Watched::default());
        assert_eq!(decision, Some(Decision::LeaveOut), "{file}");
        assert_eq!(told, [], "{file}");
    }
}
