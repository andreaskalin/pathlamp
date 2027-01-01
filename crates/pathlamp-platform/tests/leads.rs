//! Where a path leads as Windows follows it ([`leads_on`]), on a disk that
//! is only a list in the test. It fails the test when it is asked for a
//! path with a link before its end, or on another server than the reader's:
//! that is the look that contacts one, and on every system it is wrong.
//! Nothing here looks at the real disk.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use pathlamp_platform::links::Node;
use pathlamp_platform::links::{Leads, Why, leads_on};
use pathlamp_platform::os::Os;
use proptest::prelude::*;

const ELSEWHERE: Leads = Leads::Away(Why::Elsewhere);
const UNTOLD: Leads = Leads::Away(Why::Untold);

/// The disks and the shares of the reader, by the paths of what is on them.
struct Machine {
    nodes: BTreeMap<String, Option<Node>>,
    asked: RefCell<Vec<String>>,
}

/// `path` with `\` alone, and in the plain form where it has one.
fn plain(path: &str) -> String {
    let path = path.replace('/', r"\");
    let path = path.strip_suffix('\\').unwrap_or(&path);
    match path.strip_prefix(r"\\?\") {
        Some(rest) if rest.starts_with(r"UNC\") => format!(r"\{}", &rest[3..]),
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_owned(),
        _ => path.to_owned(),
    }
}

fn link(text: &str) -> Option<Node> {
    Some(Node::Link(text.into()))
}

const FILE: Option<Node> = Some(Node::File);

/// A link that cannot be read, as one of WSL.
const UNREADABLE: Option<Node> = None;

impl Machine {
    fn new<'a>(nodes: impl IntoIterator<Item = (&'a str, Option<Node>)>) -> Machine {
        let nodes = nodes.into_iter().map(|(path, node)| (plain(path), node));
        Machine {
            nodes: nodes.collect(),
            asked: RefCell::default(),
        }
    }

    #[track_caller]
    fn look(&self, path: &Path) -> io::Result<Node> {
        let path = plain(path.to_str().unwrap());
        self.asked.borrow_mut().push(path.clone());
        assert!(
            !path.contains(".."),
            "{path} is not where the system would look"
        );
        let is_on_it = path.as_bytes().get(1) == Some(&b':')
            || path.to_ascii_lowercase().starts_with(r"\\corp\")
            || path.starts_with(r"\\?\Volume{");
        assert!(is_on_it, "a look at {path} contacts another server");
        for (at, _) in path.match_indices('\\') {
            let before = self.nodes.get(&path[..at]);
            let is_link = matches!(before, Some(None | Some(Node::Link(_))));
            assert!(!is_link, "a look at {path} goes through {}", &path[..at]);
        }
        let below = format!(r"{path}\");
        match self.nodes.get(&path) {
            Some(Some(node)) => Ok(node.clone()),
            Some(None) => Err(io::Error::other("Unsupported reparse point type")),
            None if self.nodes.keys().any(|node| node.starts_with(&below)) => Ok(Node::Directory),
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }

    #[track_caller]
    fn leads(&self, path: &str, base: &str) -> Leads {
        self.asked.borrow_mut().clear();
        let (path, base) = (Path::new(path), Path::new(base));
        leads_on(Os::Windows, path, base, &mut |path| self.look(path))
    }

    fn asked(&self) -> Vec<String> {
        self.asked.take()
    }
}

/// Where `C:\p\l\x.md` leads from `C:\p`, when `l` is a link that says
/// `text`, and `others` are there too.
#[track_caller]
fn through(text: &str, others: &[(&str, Option<Node>)]) -> Leads {
    let mut nodes = vec![(r"C:\p\l", link(text))];
    nodes.extend_from_slice(others);
    Machine::new(nodes).leads(r"C:\p\l\x.md", r"C:\p")
}

/// Every way to write a share of the server `srv` in a link.
const SHARES: [&str; 11] = [
    r"\\srv\share",
    "//srv/share",
    r"\/EVIL\share",
    r"\\srv@SSL@443\share",
    r"\\srv@8080\share",
    r"\\corp.example.org\docs",
    r"\\?\UNC\srv\share",
    r"\\?\unc\srv\share",
    r"\\.\UNC\srv\share",
    r"\??\UNC\srv\share",
    "//?/UNC/srv/share",
];

// Away.

#[test]
fn a_link_to_a_share_leads_away_however_it_is_written() {
    for text in SHARES {
        for path in [r"C:\p\l", r"C:\p\l\x.md", r"C:\p\l\deep\x.md"] {
            let machine = Machine::new([(r"C:\p\l", link(text))]);
            assert_eq!(machine.leads(path, r"C:\p"), ELSEWHERE, "{text}, {path}");
            assert_eq!(machine.asked(), [r"C:\p\l"], "{text}, {path}");
        }
    }
}

#[test]
fn a_link_to_a_device_leads_away() {
    for text in [
        r"\\.\pipe\srv",
        r"\??\pipe\srv",
        r"\\.\COM1",
        r"\\?\GLOBALROOT\Device\Mup\srv\share",
        r"\??\GLOBALROOT\Device\NamedPipe\srv",
        r"\\?\Volume{no-number}\x",
    ] {
        assert_eq!(through(text, &[]), ELSEWHERE, "{text}");
    }
}

#[test]
fn a_path_that_names_a_server_itself_is_not_looked_at() {
    let machine = Machine::new([]);
    for path in SHARES {
        assert_eq!(machine.leads(path, r"C:\p"), ELSEWHERE, "{path}");
        assert_eq!(machine.asked(), [""; 0], "{path}");
    }
}

#[test]
fn a_link_by_way_of_others_leads_away() {
    // One that is taken from the directory it is in.
    let far = (r"C:\far", link(r"\\srv\share"));
    assert_eq!(through(r"..\far", std::slice::from_ref(&far)), ELSEWHERE);
    assert_eq!(through(r"\far", std::slice::from_ref(&far)), ELSEWHERE);
    assert_eq!(through(r"C:\far", std::slice::from_ref(&far)), ELSEWHERE);
    assert_eq!(through(r"\\?\C:\far", &[far]), ELSEWHERE);
    // A chain, and one in the middle of what a link says.
    let chain = [
        (r"C:\p\a", link("b")),
        (r"C:\p\b", link(r"\\?\C:\q\c")),
        (r"C:\q\c", link(r"\\srv\share")),
    ];
    assert_eq!(through("a", &chain), ELSEWHERE);
    assert_eq!(through(r"b\d\e", &chain), ELSEWHERE);
}

/// A relative link is taken from the directory that it is in, not from the
/// one through which it was reached.
#[test]
fn a_relative_link_behind_another_goes_on_from_its_real_directory() {
    let machine = Machine::new([
        (r"C:\p\l", link(r"C:\real\deep")),
        (r"C:\real\deep\m", link(r"..\out")),
        (r"C:\real\out", link(r"\\srv\share")),
        (r"C:\p\out", FILE),
    ]);
    assert_eq!(machine.leads(r"C:\p\l\m", r"C:\p"), ELSEWHERE);
}

/// Windows takes `..` out of the text of a path before it looks.
#[test]
fn a_link_after_a_step_up_leads_away_and_one_before_it_is_not_met() {
    let machine = Machine::new([
        (r"C:\p\l", link(r"\\srv\share")),
        (r"C:\p\docs\a.md", FILE),
        (r"C:\p\x.md", FILE),
    ]);
    let leads = |path| machine.leads(path, r"C:\p\docs");
    assert_eq!(leads(r"C:\p\docs\..\l\x.md"), ELSEWHERE);
    assert_eq!(leads("C:/p/docs/../l/x.md"), ELSEWHERE);
    assert_eq!(leads(r"C:\p\l\..\x.md"), Leads::Here);
}

// Nobody can tell.

#[test]
fn a_loop_ends_and_leads_away() {
    let looped = [(r"C:\p\m", link("l"))];
    assert_eq!(through("m", &looped), UNTOLD);
    assert_eq!(through("l", &[]), UNTOLD);
}

/// The path at the end of `count` links, one after the other.
fn chain_of(count: usize) -> Leads {
    let names: Vec<String> = (0..=count).map(|n| format!(r"C:\p\{n}")).collect();
    let mut nodes: Vec<_> = names[..count]
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), link(&(n + 1).to_string())))
        .collect();
    nodes.push((&names[count], FILE));
    Machine::new(nodes).leads(r"C:\p\0", r"C:\p")
}

#[test]
fn no_more_than_forty_links_are_gone_through() {
    assert_eq!(chain_of(40), Leads::Here);
    assert_eq!(chain_of(41), UNTOLD);
}

/// Whether the system takes `a\..` for nothing or goes through `a` first is
/// not known for the text of a link.
#[test]
fn a_link_whose_text_is_not_sure_leads_away() {
    let there = [(r"C:\p\b\x.md", FILE), (r"C:\p\a\x.md", FILE)];
    for text in [r"a\..\b", r"C:\p\a\..\b", "C:b", r"..\..\..\p\b"] {
        assert_eq!(through(text, &there), UNTOLD, "{text}");
    }
}

#[test]
fn a_link_that_cannot_be_read_leads_nobody_can_tell_where() {
    let machine = Machine::new([(r"C:\p\l", UNREADABLE)]);
    for path in [r"C:\p\l", r"C:\p\l\x.md"] {
        assert_eq!(machine.leads(path, r"C:\p"), UNTOLD, "{path}");
    }
}

// Nowhere.

#[test]
fn a_path_with_a_part_that_is_not_there_leads_nowhere() {
    let machine = Machine::new([
        (r"C:\p\a.md", FILE),
        (r"C:\p\l", link("gone")),
        (r"C:\p\m", link(r"\\srv\share")),
    ]);
    for path in [
        r"C:\p\none",
        r"C:\p\none\m\x.md",
        r"C:\p\l",
        r"C:\p\l\x.md",
        r"C:\p\a.md\x.md",
    ] {
        assert_eq!(machine.leads(path, r"C:\p"), Leads::Nowhere, "{path}");
    }
}

// What is the reader's own is gone through, and a link behind it is met.

#[test]
fn a_link_to_a_disk_of_this_computer_is_gone_through() {
    let volume = r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}";
    for (text, disk) in [
        (r"D:\data".to_owned(), r"D:\data".to_owned()),
        (r"\\?\D:\data".to_owned(), r"D:\data".to_owned()),
        // A letter that the reader has mapped to a share.
        (r"Z:\data".to_owned(), r"Z:\data".to_owned()),
        (format!(r"{volume}\"), volume.to_owned()),
        (format!(r"{volume}\data"), format!(r"{volume}\data")),
        (
            format!(r"\??\{}\data", &volume[4..]),
            format!(r"{volume}\data"),
        ),
    ] {
        let (file, away) = (format!(r"{disk}\x.md"), format!(r"{disk}\away"));
        let machine = Machine::new([
            (r"C:\p\l", link(&text)),
            (&file, FILE),
            (&away, link(r"\\srv\share")),
        ]);
        let leads = |path| machine.leads(path, r"C:\p");
        assert_eq!(leads(r"C:\p\l\x.md"), Leads::Here, "{text}");
        assert_eq!(leads(r"C:\p\l\none.md"), Leads::Nowhere, "{text}");
        assert_eq!(leads(r"C:\p\l\away\x.md"), ELSEWHERE, "{text}");
    }
}

#[test]
fn the_server_of_the_base_is_the_readers_and_another_is_not() {
    let nodes = [
        (r"\\corp\docs\p\own", link(r"\\corp\other")),
        (r"\\corp\docs\p\long", link(r"\\?\UNC\CORP\other")),
        (r"\\corp\docs\p\l", link(r"\\srv\share")),
        (r"\\corp\docs\p\disk", link(r"C:\data")),
        (r"\\corp\other\x.md", FILE),
        (r"\\corp\other\away", link(r"\\srv\share")),
        (r"C:\data\x.md", FILE),
        (r"C:\p\l", link(r"\\corp\other")),
    ];
    let mut nodes = nodes.to_vec();
    // The server's name in capitals is the same server.
    nodes.push((r"\\CORP\other\x.md", FILE));
    let machine = Machine::new(nodes);
    let leads = |path| machine.leads(path, r"\\corp\docs\p");
    assert_eq!(leads(r"\\corp\docs\p\own\x.md"), Leads::Here);
    assert_eq!(leads(r"\\corp\docs\p\long\x.md"), Leads::Here);
    assert_eq!(leads(r"\\corp\docs\p\own\away"), ELSEWHERE);
    assert_eq!(leads(r"\\corp\docs\p\l\x.md"), ELSEWHERE);
    assert_eq!(leads(r"\\corp\docs\p\disk\x.md"), Leads::Here);
    // The same server is another one from a directory on a disk.
    assert_eq!(machine.leads(r"C:\p\l\x.md", r"C:\p"), ELSEWHERE);
}

/// The base is canonical, so there is no link in what it shares with a
/// path, and looking there costs.
#[test]
fn only_the_parts_that_are_not_the_bases_are_looked_at() {
    let machine = Machine::new([(r"C:\p\docs\deep\x.md", FILE), (r"C:\p\src\a.rs", FILE)]);
    let leads = |path| machine.leads(path, r"C:\p\docs");
    assert_eq!(leads(r"C:\p\docs\deep\x.md"), Leads::Here);
    let parts = [r"C:\p\docs\deep", r"C:\p\docs\deep\x.md"];
    assert_eq!(machine.asked(), parts);
    assert_eq!(leads(r"C:\p\docs\..\src\a.rs"), Leads::Here);
    assert_eq!(machine.asked(), [r"C:\p\src", r"C:\p\src\a.rs"]);
    assert_eq!(leads(r"C:\p\docs"), Leads::Here);
    assert_eq!(machine.asked(), [""; 0]);
    // A name that only begins as the base's does is another.
    assert_eq!(leads(r"C:\p\docs2\x.md"), Leads::Nowhere);
}

// Any tree of links, against a model of its own.

/// What a link of the tree says.
#[derive(Debug, Clone)]
enum Says {
    /// So many steps up, and then these names.
    Relative(usize, Vec<&'static str>),
    Absolute(Vec<&'static str>),
    Share,
    Unreadable,
}

/// What is in the tree at a path; every other path above one is a
/// directory.
type Places = BTreeMap<Vec<&'static str>, Option<Says>>;

/// Where `path` leads, by the tree alone: names are taken one by one, and
/// what a link says is put before those that are left.
fn model(places: &Places, path: &[&'static str]) -> Leads {
    let mut ahead: Vec<Option<&'static str>> = path.iter().rev().copied().map(Some).collect();
    let mut at: Vec<&'static str> = Vec::new();
    let mut links = 0;
    while let Some(step) = ahead.pop() {
        let Some(name) = step else {
            if at.pop().is_none() {
                return UNTOLD;
            }
            continue;
        };
        at.push(name);
        let says = match places.get(&at) {
            Some(Some(says)) => says,
            Some(None) if ahead.is_empty() => return Leads::Here,
            Some(None) => return Leads::Nowhere,
            None if places.keys().any(|place| place.starts_with(&at)) => continue,
            None => return Leads::Nowhere,
        };
        links += 1;
        if links > 40 {
            return UNTOLD;
        }
        let names = match says {
            Says::Share => return ELSEWHERE,
            Says::Unreadable => return UNTOLD,
            Says::Absolute(names) => {
                at.clear();
                names
            }
            Says::Relative(up, names) => {
                at.pop();
                ahead.extend(names.iter().rev().copied().map(Some));
                ahead.extend(std::iter::repeat_n(None, *up));
                continue;
            }
        };
        ahead.extend(names.iter().rev().copied().map(Some));
    }
    Leads::Here
}

fn names(count: std::ops::Range<usize>) -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(prop::sample::select(vec!["a", "b", "c"]), count)
}

fn says() -> impl Strategy<Value = Option<Says>> {
    prop_oneof![
        2 => Just(None),
        4 => (0..3_usize, names(1..3)).prop_map(|(up, names)| Some(Says::Relative(up, names))),
        3 => names(1..4).prop_map(|names| Some(Says::Absolute(names))),
        2 => Just(Some(Says::Share)),
        1 => Just(Some(Says::Unreadable)),
    ]
}

/// Files and links, none of them below another.
fn places() -> impl Strategy<Value = Places> {
    prop::collection::vec((names(1..4), says()), 1..12).prop_map(|all| {
        let mut places = Places::new();
        for (path, says) in all {
            let clash = |other: &Vec<_>| other.starts_with(&path) || path.starts_with(other);
            if !places.keys().any(clash) {
                places.insert(path, says);
            }
        }
        places
    })
}

fn node_of(says: &Option<Says>) -> Option<Node> {
    match says {
        None => FILE,
        Some(Says::Relative(up, names)) => {
            link(&format!("{}{}", r"..\".repeat(*up), names.join(r"\")))
        }
        Some(Says::Absolute(names)) => link(&format!(r"\\?\C:\{}", names.join(r"\"))),
        Some(Says::Share) => link(r"\\?\UNC\srv\share"),
        Some(Says::Unreadable) => UNREADABLE,
    }
}

proptest! {
    /// The machine fails the test at a look behind any link, so a link that
    /// leads away is never gone through; and the answer is the model's.
    #[test]
    fn nothing_behind_a_link_is_asked_for(places in places(), path in names(1..5)) {
        let written = |path: &[&str]| format!(r"C:\{}", path.join(r"\"));
        let nodes: Vec<_> = places
            .iter()
            .map(|(path, says)| (written(path), node_of(says)))
            .collect();
        let machine = Machine::new(nodes.iter().map(|(path, node)| (&**path, node.clone())));
        let found = machine.leads(&written(&path), r"C:\base");
        prop_assert_eq!(found, model(&places, &path));
    }
}
