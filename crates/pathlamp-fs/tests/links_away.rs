//! What is looked at because a document is shown goes through no link to
//! another server: the paths in its text, the `.git` that says where the
//! project is, and its `.editorconfig`. By Windows' rules for paths, on a
//! Unix system, where such a link leads to what is beside it.
#![cfg(unix)]

#[path = "../../../test-support/links_away.rs"]
mod links_away;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use links_away::{Place, SHARE, Watched, link_to, link_to_share};
use pathlamp_fs::{
    Ask, EditorConfig, LeftOut, Resolved, Untold, editorconfig_in, project_root_in, resolve_in,
};
use pathlamp_platform::links::Why;
use pathlamp_platform::regular::Refusal;

// The paths in a document.

/// A project with `docs/a.md`, `docs/b.md` and links in `docs` and at its
/// top, each to a place with `x.md`.
struct Project {
    place: Place,
    watched: Arc<Watched>,
}

impl Project {
    fn new() -> Project {
        let place = Place::new();
        place.directory(".git");
        place.write("docs/a.md", "# Usage\n");
        place.write("docs/b.md", "# Usage\n");
        let at = |name: &str| place.dir.join(name);
        let away = [at("docs/l"), at("docs/m"), at("docs/deep/n"), at("top")];
        place.directory("docs/deep");
        for link in [&away[0], &away[2], &away[3]] {
            place.write(link_to_share(link).join("x.md"), "# Usage\n");
        }
        // To another link.
        link_to(&away[1], "l");
        // One of WSL, and one that stays.
        place.write("real/x.md", "# Usage\n");
        link_to(&at("docs/w"), "../real");
        link_to(&at("docs/near"), "../real");
        let away: Vec<&Path> = away.iter().map(PathBuf::as_path).collect();
        let watched = Watched::new(&away).with_unreadable(&at("docs/w"));
        Project {
            watched: Arc::new(watched),
            place,
        }
    }

    fn resolve(&self, ask: Ask, target: &str) -> Resolved {
        let from = self.place.dir.join("docs/a.md");
        resolve_in(&self.watched.sight(), ask, target, &from, &self.place.dir)
    }
}

/// Each of them leads away: from the document's directory, with a step up,
/// from the top of the project, and to what is not there.
const TARGETS: [&str; 9] = [
    "l/x.md",
    "l",
    "l/none.md",
    "./deep/../l/x.md",
    "../docs/l/x.md",
    "m/x.md",
    "deep/n/x.md",
    "w/x.md",
    "top/x.md",
];

#[test]
fn a_path_through_a_link_that_leads_away_is_not_looked_at_for_the_text() {
    let project = Project::new();
    let absolute = project.place.dir.join("docs/l/x.md");
    let targets = TARGETS.into_iter().chain(absolute.to_str());
    for target in targets {
        for target in [target.to_owned(), format!("{target}#usage")] {
            let resolved = project.resolve(Ask::Text, &target);
            project.watched.assert_no_contact(&target);
            assert!(resolved.unchecked, "{target}: {resolved:?}");
            assert!(!resolved.exists, "{target}: {resolved:?}");
            assert!(resolved.outside_root, "{target}: {resolved:?}");
        }
    }
}

// Where the project is.

/// What is at the link's end is not known; that a `.git` is there is.
#[test]
fn a_git_that_leads_away_still_says_where_the_project_is() {
    for something_there in [false, true] {
        let place = Place::new();
        let file = place.write("p/docs/a.md", "a\n");
        let (root, git) = (place.dir.join("p"), place.dir.join("p/.git"));
        let leads_to = link_to_share(&git);
        if something_there {
            fs::create_dir(leads_to).unwrap();
        }
        let watched = Arc::new(Watched::new(&[&git]));
        for path in [&file, &root.join("docs"), &root] {
            let found = project_root_in(&watched.sight(), path, &place.dir);
            watched.assert_no_contact(&format!("the project of {}", path.display()));
            assert_eq!(found, root, "{}", path.display());
        }
        let resolved = resolve_in(&watched.sight(), Ask::Text, "docs/a.md", &file, &place.dir);
        watched.assert_no_contact("a target from the top");
        assert!(resolved.exists && !resolved.outside_root, "{resolved:?}");
    }
}

#[test]
fn a_git_that_cannot_be_read_still_says_where_the_project_is() {
    let place = Place::new();
    let file = place.write("p/a.md", "a\n");
    let git = place.dir.join("p/.git");
    link_to(&git, "nothing");
    let watched = Arc::new(Watched::default().with_unreadable(&git));
    let found = project_root_in(&watched.sight(), &file, &place.dir);
    watched.assert_no_contact("the project");
    assert_eq!(found, place.dir.join("p"));
}

// `.editorconfig`.

/// `p/docs/a.md`, whose `.editorconfig` in `p` is a link, and what says that
/// a tab is 3 wide where the link leads; one above says 5.
struct Settings {
    place: Place,
    file: PathBuf,
    link: PathBuf,
}

const THREE: &str = "root = true\n[*]\ntab_width = 3\n";

impl Settings {
    fn new() -> Settings {
        let place = Place::new();
        place.write(".editorconfig", "root = true\n[*]\ntab_width = 5\n");
        let file = place.write("p/docs/a.md", "a\n");
        let link = place.dir.join("p/.editorconfig");
        Settings { place, file, link }
    }

    fn read(&self, watched: Watched) -> (Option<u8>, Vec<LeftOut>) {
        let mut untold = Untold::new();
        let EditorConfig { tab_width, .. } =
            editorconfig_in(&Arc::new(watched).sight(), &self.file);
        let mut told = untold.take();
        told.retain(|file| file.path.starts_with(&self.place.dir));
        (tab_width, told)
    }

    fn left_out(&self, why: Why) -> Vec<LeftOut> {
        let (path, why) = (self.link.clone(), Refusal::LeadsAway(why));
        vec![LeftOut { path, why }]
    }
}

#[test]
fn an_editorconfig_that_leads_away_is_left_out_and_told() {
    let settings = Settings::new();
    fs::write(link_to_share(&settings.link), THREE).unwrap();
    let (tab_width, told) = settings.read(Watched::default());
    assert_eq!(tab_width, Some(5));
    assert_eq!(told, settings.left_out(Why::Elsewhere));
}

#[test]
fn an_editorconfig_by_way_of_another_link_is_left_out_and_told() {
    let settings = Settings::new();
    link_to(&settings.link, "../shared");
    fs::write(link_to_share(&settings.place.dir.join("shared")), THREE).unwrap();
    let (tab_width, told) = settings.read(Watched::default());
    assert_eq!(tab_width, Some(5));
    assert_eq!(told, settings.left_out(Why::Elsewhere));
}

#[test]
fn an_editorconfig_that_is_a_link_nobody_can_read_is_left_out_and_told_apart() {
    let settings = Settings::new();
    settings.place.write("p/real", THREE);
    link_to(&settings.link, "real");
    let watched = Watched::default().with_unreadable(&settings.link);
    let (tab_width, told) = settings.read(watched);
    assert_eq!(tab_width, Some(5));
    assert_eq!(told, settings.left_out(Why::Untold));
}

// What the reader is told.

/// Of a link that cannot be read it is not said that it leads to a server:
/// nobody knows.
#[test]
fn the_reader_is_told_which_of_the_two_it_is() {
    let told = |why| {
        let path = PathBuf::from("/p/.editorconfig");
        let why = Refusal::LeadsAway(why);
        LeftOut { path, why }.to_string()
    };
    let elsewhere = told(Why::Elsewhere);
    let begins = "/p/.editorconfig is left out: it ";
    assert!(elsewhere.starts_with(begins), "{elsewhere}");
    assert!(elsewhere.contains("another server"), "{elsewhere}");
    let untold = told(Why::Untold);
    assert!(untold.starts_with(begins), "{untold}");
    assert!(untold.contains("cannot tell where it leads"), "{untold}");
    for claim in ["server", "share", "network"] {
        assert!(!untold.contains(claim), "{untold}");
    }
}
