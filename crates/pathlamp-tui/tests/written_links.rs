//! The links of markdown shown as it is written (markdown 6,
//! markdown-as-written): they are the links of `doc.links`, by the same
//! ids, and they are selected, followed, copied and given to the terminal
//! as in the rendered view.

mod written_common;

use std::collections::BTreeSet;

use pathlamp_tui::Size;
use serde_json::{Value, json};
use written_common::*;

const SIZE: Size = Size {
    width: 70,
    height: 30,
};

/// A link of each kind, one after the other on the screen.
const TEXT: &str = "\
Before [inline](a.md) after.

| name | page |
|------|------|
| x | [in a cell](b.md) |

A [link over
two lines](c.md) ends.

An [![image](pic.png)](d.md) in a link.

A [reference][ref], a [shortcut] and <https://example.org/auto>.

> - a [quoted](e.md) one

A note[^n], and docs/found.md in prose.

[ref]: f.md
[shortcut]: g.md
[^n]: The note.
";

const FILES: [&str; 8] = [
    "a.md",
    "b.md",
    "c.md",
    "d.md",
    "e.md",
    "f.md",
    "g.md",
    "docs/found.md",
];

fn open(text: &str) -> Viewer {
    let mut files = vec![
        ("doc.md", text),
        ("pic.png", "not looked into"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];
    let bodies: Vec<String> = FILES.iter().map(|name| format!("# {name}\n")).collect();
    files.extend(FILES.iter().copied().zip(bodies.iter().map(String::as_str)));
    let mut v = viewer_with(&files, SIZE, &[]);
    // The implicit links have come.
    v.settle();
    assert_eq!(v.ok("doc.links", json!({}))["complete"], true);
    v
}

fn open_written(text: &str) -> Viewer {
    let mut v = open(text);
    v.write_out();
    v
}

/// The links of `doc.links`: id and target.
fn links(v: &mut Viewer) -> Vec<(String, String)> {
    let links = v.ok("doc.links", json!({}))["links"].clone();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    links
        .as_array()
        .unwrap()
        .iter()
        .map(|link| (text(&link["id"]), text(&link["target"])))
        .collect()
}

/// The ids of the links on the screen, as the hints have them.
fn on_screen(v: &mut Viewer) -> BTreeSet<String> {
    let labels = v.ok("hints.show", json!({}))["labels"].clone();
    v.ok("hints.cancel", json!({}));
    let labels = labels.as_array().unwrap().iter();
    labels
        .flat_map(|label| label["links"].as_array().unwrap().clone())
        .map(|id| id.as_str().unwrap().to_owned())
        .collect()
}

fn next(v: &mut Viewer) {
    v.ok("view.goto", json!({"target": "link", "direction": "next"}));
}

/// The premise: the text has the links it is meant to have.
#[track_caller]
fn assert_has(v: &mut Viewer, targets: &[&str]) {
    let links = links(v);
    for target in targets {
        let has = |(_, t): &(String, String)| t == target;
        assert!(links.iter().any(has), "no link to {target}: {links:?}");
    }
}

#[test]
fn every_link_of_the_document_is_there_by_its_id() {
    let mut v = open_written(TEXT);
    assert_has(&mut v, &FILES);
    assert_has(&mut v, &["pic.png", "https://example.org/auto"]);
    let ids: BTreeSet<String> = links(&mut v).into_iter().map(|(id, _)| id).collect();
    assert_eq!(on_screen(&mut v), ids);
}

/// The target of the focused link, by copying it; empty for a footnote,
/// which has none to copy.
fn focused(v: &mut Viewer) -> String {
    match v.dispatch("sel.yank", json!({"target": "link"})) {
        Ok(_) => copied().unwrap(),
        Err(error) => {
            assert_eq!(error["data"]["kind"], "nav.no_target", "{error}");
            String::new()
        }
    }
}

/// `next` goes through them, each once, in the order they are written;
/// what is copied is the target the rendered view copies.
#[test]
fn links_are_selected_in_order_and_copied() {
    let mut v = open_written(TEXT);
    let count = links(&mut v).len();
    let mut through = Vec::new();
    for _ in 0..count {
        next(&mut v);
        through.push(focused(&mut v));
    }
    next(&mut v);
    assert_eq!(focused(&mut v), *through.last().unwrap(), "no more");
    // By the name at the end: a copied target may be a whole path.
    let place = |name: &str| {
        let at = through.iter().position(|target| target.ends_with(name));
        at.unwrap_or_else(|| panic!("{name} is not among {through:?}"))
    };
    let order = [
        "a.md",
        "b.md",
        "c.md",
        "pic.png",
        "f.md",
        "g.md",
        "https://example.org/auto",
        "e.md",
        "docs/found.md",
    ];
    let places: Vec<usize> = order.iter().map(|name| place(name)).collect();
    assert!(places.is_sorted(), "{through:?}");
    // The link the image is in begins before it and ends after it.
    let around = place("d.md");
    assert!(
        around > place("c.md") && around < place("f.md"),
        "{through:?}"
    );

    // The rendered view copies the same for a link both views draw.
    let mut rendered = open(TEXT);
    next(&mut rendered);
    assert_eq!(focused(&mut rendered), rendered.path("a.md"));
    assert_eq!(through[0], v.path("a.md"));
}

#[test]
fn a_followed_link_leads_where_it_does_rendered_and_back_leads_here() {
    for (id, target) in links(&mut open(TEXT)) {
        if !FILES.contains(&target.as_str()) {
            continue;
        }
        let mut v = open_written(TEXT);
        let mut steps = 0;
        // Until the focused link is the one with this id.
        loop {
            next(&mut v);
            let copied = focused(&mut v);
            if copied.ends_with(&target) && !copied.is_empty() {
                break;
            }
            steps += 1;
            assert!(steps < 20, "{target} ({id}) was never selected");
        }
        let followed = v.ok("view.follow", json!({}));
        assert_eq!(followed["kind"], "location", "{target}: {followed}");
        let path = followed["location"]["path"].as_str().unwrap();
        assert!(path.ends_with(&target), "{path} for {target}");
        v.assert_shows(&format!("# {target}"));
        v.ok("nav.back", json!({}));
        assert_eq!(v.format(), as_written());
        v.assert_shows("Before [inline](a.md) after.");
    }
}

#[test]
fn a_hint_follows_its_link() {
    let mut v = open_written(TEXT);
    let labels = v.ok("hints.show", json!({}))["labels"].clone();
    let label = labels.as_array().unwrap().iter();
    let label = label.clone().find(|l| l["target"] == "b.md").unwrap();
    for key in label["label"].as_str().unwrap().chars() {
        v.ok("hints.type", json!({"key": key.to_string()}));
    }
    v.assert_shows("# b.md");
}

/// The cells of a link's text are its, on both rows of one over two
/// lines, and the words around it are nobody's.
#[test]
fn the_terminal_is_given_the_uri_the_rendered_view_gives_it() {
    let mut rendered = open(TEXT);
    let mut v = open_written(TEXT);
    // Of the two viewers' directories, the names differ.
    let of = |v: &mut Viewer, text: &str| -> Vec<Option<String>> {
        let dir = v.dir.file_name().unwrap().to_str().unwrap().to_owned();
        let uris = v.hyperlinks(text).into_iter();
        uris.map(|uri| uri.map(|uri| uri.replace(&dir, "DIR")))
            .collect()
    };
    for text in [
        "inline",
        "in a cell",
        "reference",
        "shortcut",
        "https://example.org/auto",
        "quoted",
        "docs/found.md",
        "link over",
        "two lines",
    ] {
        let uris = of(&mut v, text);
        assert!(uris.iter().all(Option::is_some), "{text}: {uris:?}");
        assert_eq!(uris, of(&mut rendered, text), "{text}");
    }
    for text in [
        "Before ",
        " after.",
        " ends.",
        "| x | ",
        " in a link.",
        " in prose.",
    ] {
        let uris = of(&mut v, text);
        assert!(uris.iter().all(Option::is_none), "{text}: {uris:?}");
    }
}

/// A focused link is drawn as focused on every row it is on, and the
/// words beside it are not.
#[test]
fn a_link_over_two_lines_is_one_link_drawn_on_both() {
    let mut v = open_written(TEXT);
    for _ in 0..3 {
        next(&mut v);
    }
    assert!(focused(&mut v).ends_with("c.md"));
    for text in ["link over", "two lines"] {
        let marks = v.marked(text);
        assert!(marks.iter().all(|mark| *mark), "{text}: {marks:?}");
    }
    assert!(!v.marked(" ends.").contains(&true));
    assert!(!v.marked("quoted").contains(&true));
}

/// The switch lays the document out anew, which ends a focus only if the
/// link is not there; whichever, the next step is a link of the screen.
#[test]
fn links_are_selected_after_the_switch_either_way() {
    let mut v = open(TEXT);
    next(&mut v);
    v.write_out();
    next(&mut v);
    let written = focused(&mut v);
    assert!(
        FILES.iter().any(|name| written.ends_with(name)),
        "{written}"
    );
    v.render();
    next(&mut v);
    let rendered = focused(&mut v);
    assert!(
        FILES.iter().any(|name| rendered.ends_with(name)),
        "{rendered}"
    );
}

/// Two links to one place, and the same text twice: each has its own id.
#[test]
fn links_with_the_same_text_are_told_apart() {
    let text = "[x](a.md) [x](a.md) [x](b.md)\n\n[x](a.md)\n";
    let mut v = open_written(text);
    let ids: BTreeSet<String> = links(&mut v).into_iter().map(|(id, _)| id).collect();
    assert_eq!(ids.len(), 4, "the premise");
    assert_eq!(on_screen(&mut v), ids);
    let mut through = Vec::new();
    for _ in 0..4 {
        next(&mut v);
        through.push(focused(&mut v).ends_with("b.md"));
    }
    assert_eq!(through, [false, false, true, false]);
}

/// A link far into a line that is laid out in pieces.
#[test]
fn a_link_far_into_a_very_long_line_is_followed() {
    let text = format!("{}[far](a.md) end\n", "word ".repeat(5_000));
    let mut v = open_written(&text);
    v.ok("view.goto", json!({"target": "bottom"}));
    v.assert_shows("[far](a.md) end");
    next(&mut v);
    v.ok("view.follow", json!({}));
    v.assert_shows("# a.md");
}
