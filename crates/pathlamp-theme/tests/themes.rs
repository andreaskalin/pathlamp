use pathlamp_theme::{
    BackgroundMode, Color, ELEMENT_CLASSES, PLAIN_CLASSES, Theme, Underline,
    adjust_fg_for_background,
};

fn dark() -> Theme {
    Theme::builtin("dark").expect("dark is built in")
}

fn light() -> Theme {
    Theme::builtin("light").expect("light is built in")
}

#[test]
fn unknown_builtin_name_is_none() {
    assert!(Theme::builtin("solarized").is_none());
}

#[test]
fn dark_heading_1_is_cyan_bold_underlined() {
    let s = dark().resolve("heading.1");
    assert_eq!(s.fg, Some(Color::Cyan));
    assert!(s.bold);
    assert_eq!(s.underline, Underline::Single);
}

#[test]
fn dark_headings_2_to_5_are_green_yellow_blue_magenta_bold() {
    let want = [
        ("heading.2", Color::Green),
        ("heading.3", Color::Yellow),
        ("heading.4", Color::Blue),
        ("heading.5", Color::Magenta),
    ];
    for (class, colour) in want {
        let s = dark().resolve(class);
        assert_eq!(s.fg, Some(colour), "{class}");
        assert!(s.bold, "{class}");
        assert_eq!(s.underline, Underline::None, "{class}");
    }
}

#[test]
fn dark_inline_code_and_link_match_markless() {
    let code = dark().resolve("code.inline");
    assert_eq!(code.fg, Some(Color::Red));
    assert!(code.bold);
    let link = dark().resolve("link");
    assert_eq!(link.fg, Some(Color::BrightBlue));
    assert_eq!(link.underline, Underline::Single);
}

#[test]
fn fallback_drops_last_segment_then_text() {
    let t = dark();
    assert_eq!(t.resolve("heading.1.prefix"), t.resolve("heading.1"));
    assert_eq!(t.resolve("heading.2.emphasis"), t.resolve("heading.2"));
    assert_eq!(t.resolve("alert.tip.extra.deep"), t.resolve("alert.tip"));
    assert_eq!(t.resolve("no.such.class"), t.resolve("text"));
    assert_eq!(t.resolve("text"), Default::default());
}

#[test]
fn every_element_class_is_styled_except_the_plain_ones() {
    for theme in [dark(), light()] {
        for class in ELEMENT_CLASSES {
            let plain = PLAIN_CLASSES.contains(class);
            let is_default = theme.resolve(class) == Default::default();
            assert_eq!(is_default, plain, "{class} in {}", theme.name());
        }
    }
}

#[test]
fn plain_classes_are_part_of_the_vocabulary() {
    for class in PLAIN_CLASSES {
        assert!(ELEMENT_CLASSES.contains(class), "{class}");
    }
}

#[test]
fn vocabulary_has_no_duplicates() {
    let mut seen = std::collections::BTreeSet::new();
    for class in ELEMENT_CLASSES {
        assert!(seen.insert(*class), "{class} listed twice");
    }
}

#[test]
fn builtin_files_contain_no_background_key() {
    for src in [
        include_str!("../themes/dark.toml"),
        include_str!("../themes/light.toml"),
    ] {
        assert!(!src.contains("bg"), "built-in theme mentions a background");
        assert!(!src.contains("background"));
    }
}

#[test]
fn schema_rejects_a_background_key() {
    let err = Theme::from_toml("[classes.\"heading.1\"]\nbg = \"red\"\n").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("bg"), "{msg}");
    assert!(msg.contains("heading.1"), "{msg}");
}

#[test]
fn schema_rejects_background_spelled_out() {
    for key in ["background", "bg", "on"] {
        let src = format!("[classes.link]\n{key} = \"blue\"\n");
        assert!(Theme::from_toml(&src).is_err(), "{key}");
    }
}

#[test]
fn user_file_overrides_one_class_and_leaves_the_rest() {
    let user = Theme::from_toml(
        "[classes.\"heading.1\"]\nfg = \"#ff8800\"\nitalic = true\nunderline = \"curly\"\n",
    )
    .unwrap();
    let base = dark();
    let s = user.resolve("heading.1");
    assert_eq!(s.fg, Some(Color::Rgb(255, 136, 0)));
    assert!(s.italic);
    assert!(!s.bold, "an overridden class is replaced, not merged");
    assert_eq!(s.underline, Underline::Curly);
    for class in ELEMENT_CLASSES
        .iter()
        .filter(|c| !c.starts_with("heading.1"))
    {
        assert_eq!(user.resolve(class), base.resolve(class), "{class}");
    }
}

#[test]
fn user_file_can_choose_the_light_base() {
    let user = Theme::from_toml("base = \"light\"\n").unwrap();
    for class in ELEMENT_CLASSES {
        assert_eq!(user.resolve(class), light().resolve(class), "{class}");
    }
    assert_eq!(user.background_mode(), BackgroundMode::Light);
}

#[test]
fn user_file_defaults_to_the_dark_base() {
    let user = Theme::from_toml("").unwrap();
    for class in ELEMENT_CLASSES {
        assert_eq!(user.resolve(class), dark().resolve(class), "{class}");
    }
}

#[test]
fn user_file_may_define_new_classes() {
    let user = Theme::from_toml("[classes.\"token.keyword\"]\nfg = \"magenta\"\n").unwrap();
    assert_eq!(user.resolve("token.keyword").fg, Some(Color::Magenta));
}

#[test]
fn errors_name_the_offending_key() {
    let cases = [
        ("[classes.link]\nfg = \"chartreuse\"\n", "chartreuse"),
        ("[classes.link]\nbold = 3\n", "bold"),
        ("[classes.link]\nunderline = \"wavy\"\n", "wavy"),
        ("base = \"neon\"\n", "neon"),
        ("colours = 1\n", "colours"),
        ("[classes.link\n", "line"),
    ];
    for (src, needle) in cases {
        let msg = Theme::from_toml(src).unwrap_err().to_string();
        assert!(msg.contains(needle), "{needle} not in {msg}");
    }
    let msg = Theme::from_toml("[classes.link]\nfg = \"nope\"\n")
        .unwrap_err()
        .to_string();
    assert!(msg.contains("link"), "{msg}");
}

#[test]
fn colours_parse_by_name_and_hex() {
    let src = "[classes.text]\nfg = \"bright-black\"\n[classes.link]\nfg = \"#0a0B0c\"\n";
    let t = Theme::from_toml(src).unwrap();
    assert_eq!(t.resolve("text").fg, Some(Color::BrightBlack));
    assert_eq!(t.resolve("link").fg, Some(Color::Rgb(10, 11, 12)));
}

#[test]
fn dark_adjustment_matches_the_ported_formula() {
    // Expected values computed by hand from markless's formula:
    // luma = .2126 r + .7152 g + .0722 b; luma < 1 unchanged;
    // new = (luma - 175) * 0.45 + 175; channels scaled by new / luma.
    let cases = [
        ((200, 100, 50), (254, 127, 63)),
        ((255, 255, 255), (211, 211, 211)),
        ((30, 30, 30), (110, 110, 110)),
        ((0, 0, 255), (0, 0, 255)),
        ((0, 0, 0), (0, 0, 0)),
        ((100, 200, 150), (100, 200, 150)),
        ((255, 200, 0), (239, 188, 0)),
    ];
    for ((r, g, b), (er, eg, eb)) in cases {
        let got = adjust_fg_for_background(Color::Rgb(r, g, b), BackgroundMode::Dark);
        assert_eq!(got, Color::Rgb(er, eg, eb), "({r},{g},{b})");
    }
}

#[test]
fn light_adjustment_matches_the_ported_formula() {
    // luma < 155 unchanged; otherwise every channel * 0.42, rounded.
    let cases = [
        ((200, 100, 50), (200, 100, 50)),
        ((255, 255, 255), (107, 107, 107)),
        ((255, 200, 0), (107, 84, 0)),
        ((100, 200, 150), (42, 84, 63)),
        ((30, 30, 30), (30, 30, 30)),
    ];
    for ((r, g, b), (er, eg, eb)) in cases {
        let got = adjust_fg_for_background(Color::Rgb(r, g, b), BackgroundMode::Light);
        assert_eq!(got, Color::Rgb(er, eg, eb), "({r},{g},{b})");
    }
}

#[test]
fn named_colours_pass_through_the_adjustment() {
    for mode in [BackgroundMode::Dark, BackgroundMode::Light] {
        assert_eq!(
            adjust_fg_for_background(Color::BrightWhite, mode),
            Color::BrightWhite
        );
    }
}

#[test]
fn style_adjustment_touches_only_the_colour() {
    let s = dark().resolve("heading.1");
    assert_eq!(s.adjusted_for(BackgroundMode::Light), s);
    let rgb = pathlamp_theme::Style {
        fg: Some(Color::Rgb(255, 255, 255)),
        bold: true,
        ..Default::default()
    };
    let a = rgb.adjusted_for(BackgroundMode::Dark);
    assert_eq!(a.fg, Some(Color::Rgb(211, 211, 211)));
    assert!(a.bold);
}

#[test]
fn builtin_modes() {
    assert_eq!(dark().background_mode(), BackgroundMode::Dark);
    assert_eq!(light().background_mode(), BackgroundMode::Light);
}

mod props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn resolve_never_panics_and_is_deterministic(class in "[a-z.0-9]{0,24}") {
            let t = dark();
            prop_assert_eq!(t.resolve(&class), t.resolve(&class));
        }

        #[test]
        fn adjustment_is_total_and_keeps_black_black(r: u8, g: u8, b: u8) {
            for mode in [BackgroundMode::Dark, BackgroundMode::Light] {
                let _ = adjust_fg_for_background(Color::Rgb(r, g, b), mode);
            }
            prop_assert_eq!(
                adjust_fg_for_background(Color::Rgb(0, 0, 0), BackgroundMode::Dark),
                Color::Rgb(0, 0, 0)
            );
        }
    }
}

#[test]
fn indexed_colour_parses_and_displays_as_indexed_n() {
    assert_eq!("indexed:208".parse::<Color>(), Ok(Color::Indexed(208)));
    assert_eq!("indexed:0".parse::<Color>(), Ok(Color::Indexed(0)));
    assert_eq!(Color::Indexed(208).to_string(), "indexed:208");
}

#[test]
fn indexed_colour_rejects_bad_forms() {
    for bad in [
        "indexed:",
        "indexed:256",
        "indexed:-1",
        "indexed:x",
        "indexed 5",
    ] {
        assert!(bad.parse::<Color>().is_err(), "{bad}");
    }
}

#[test]
fn indexed_colour_round_trips_through_display() {
    for n in 0..=255u8 {
        let c = Color::Indexed(n);
        assert_eq!(c.to_string().parse::<Color>(), Ok(c));
    }
}

#[test]
fn indexed_colour_deserialises_in_a_theme_file() {
    let t = Theme::from_toml("[classes.text]\nfg = \"indexed:33\"\n").unwrap();
    assert_eq!(t.resolve("text").fg, Some(Color::Indexed(33)));
}

#[test]
fn reverse_is_an_attribute_a_theme_file_can_set() {
    let user = Theme::from_toml("[classes.link]\nreverse = true\n").unwrap();
    let style = user.resolve("link");
    assert!(style.reverse);
    assert_eq!(style.fg, None);
    assert!(!dark().resolve("link").reverse);
}

#[test]
fn the_cursor_line_overlay_is_bold_and_changes_no_colour() {
    for theme in [dark(), light()] {
        let style = theme.resolve("cursor.line");
        assert!(style.bold, "{}", theme.name());
        assert_eq!(
            style,
            pathlamp_theme::Style {
                bold: true,
                ..Default::default()
            }
        );
    }
}

#[test]
fn the_cursor_entry_overlay_is_reverse_and_changes_no_colour() {
    for theme in [dark(), light()] {
        assert!(ELEMENT_CLASSES.contains(&"cursor.entry"));
        assert_eq!(
            theme.resolve("cursor.entry"),
            pathlamp_theme::Style {
                reverse: true,
                ..Default::default()
            },
            "{}",
            theme.name()
        );
    }
}

#[test]
fn the_selection_overlay_is_reverse_and_changes_no_colour() {
    for theme in [dark(), light()] {
        assert!(ELEMENT_CLASSES.contains(&"selection"));
        assert_eq!(
            theme.resolve("selection"),
            pathlamp_theme::Style {
                reverse: true,
                ..Default::default()
            },
            "{}",
            theme.name()
        );
    }
}

#[test]
fn the_status_classes_are_reverse_and_the_position_is_kept_apart() {
    for theme in [dark(), light()] {
        for class in [
            "status",
            "status.pending",
            "status.message",
            "status.position",
        ] {
            assert!(ELEMENT_CLASSES.contains(&class), "{class}");
            assert!(theme.resolve(class).reverse, "{class} in {}", theme.name());
        }
        assert!(theme.resolve("status.position").bold);
    }
}

#[test]
fn every_token_class_is_styled_with_a_foreground_in_both_themes() {
    for theme in [dark(), light()] {
        for class in pathlamp_model::TOKEN_CLASSES {
            let s = theme.resolve(class);
            assert!(s.fg.is_some(), "{class} in {}", theme.name());
        }
    }
}

#[test]
fn a_run_that_is_not_linked_is_its_class() {
    for class in ["text", "strong", "code.inline", "heading.2", "link"] {
        assert_eq!(
            dark().resolve_run(class, false),
            dark().resolve(class),
            "{class}"
        );
    }
}

#[test]
fn a_linked_run_of_the_link_class_is_the_link_style() {
    for theme in [dark(), light()] {
        assert_eq!(theme.resolve_run("link", true), theme.resolve("link"));
    }
}

#[test]
fn a_linked_emphasis_run_keeps_its_modifiers_and_gains_the_link_look() {
    for theme in [dark(), light()] {
        let link = theme.resolve("link");
        for (class, bold, italic, strike) in [
            ("strong", true, false, false),
            ("emphasis", false, true, false),
            ("strike", false, false, true),
        ] {
            let s = theme.resolve_run(class, true);
            assert_eq!(s.fg, link.fg, "{class}");
            assert_eq!(s.underline, Underline::Single, "{class}");
            assert_eq!(
                (s.bold, s.italic, s.strikethrough),
                (bold, italic, strike),
                "{class}"
            );
        }
    }
}

#[test]
fn a_linked_code_run_keeps_its_colour_and_gains_the_underline() {
    for theme in [dark(), light()] {
        let code = theme.resolve("code.inline");
        let s = theme.resolve_run("code.inline", true);
        assert_eq!(s.fg, code.fg);
        assert_ne!(s.fg, theme.resolve("link").fg);
        assert!(s.bold);
        assert_eq!(s.underline, Underline::Single);
    }
}

#[test]
fn a_linked_run_is_underlined_whatever_its_class() {
    for theme in [dark(), light()] {
        // The directory classes are the exception: a listing's names
        // are links and draw as a tree, not as links.
        for class in ELEMENT_CLASSES
            .iter()
            .chain(PLAIN_CLASSES)
            .filter(|c| **c != "dir" && !c.starts_with("dir.") && **c != "results.link")
        {
            assert_ne!(
                theme.resolve_run(class, true).underline,
                Underline::None,
                "{class}"
            );
        }
    }
}

#[test]
fn the_directory_classes_are_in_the_vocabulary_and_styled_in_both_themes() {
    for class in [
        "dir",
        "dir.directory",
        "dir.file",
        "dir.hidden",
        "dir.error",
    ] {
        assert!(ELEMENT_CLASSES.contains(&class), "{class}");
    }
    for theme in [dark(), light()] {
        let folder = theme.resolve("dir.directory");
        assert!(folder.bold && folder.fg.is_some(), "{}", theme.name());
        assert_eq!(theme.resolve("dir.file"), Default::default());
        assert!(theme.resolve("dir.hidden").fg.is_some());
        assert!(!theme.resolve("dir.hidden").bold);
        assert!(theme.resolve("dir.error").fg.is_some());
    }
}

#[test]
fn a_directory_run_takes_its_class_only_and_no_link_look() {
    for theme in [dark(), light()] {
        for class in ["dir.directory", "dir.file", "dir.hidden", "dir.error"] {
            assert_eq!(
                theme.resolve_run(class, true),
                theme.resolve(class),
                "{class} in {}",
                theme.name()
            );
        }
        assert_eq!(
            theme.resolve_run("dir.file", true).underline,
            Underline::None
        );
    }
}

#[test]
fn the_diff_classes_have_no_background_and_the_looks_the_story_names_in_both_themes() {
    let green: Color = "green".parse().unwrap();
    let red: Color = "red".parse().unwrap();
    for theme in [dark(), light()] {
        let name = theme.name();
        for (class, colour) in [("diff.added.marker", green), ("diff.removed.marker", red)] {
            let style = theme.resolve(class);
            assert_eq!(style.fg, Some(colour), "{class} in {name}");
            assert!(style.reverse, "{class} in {name}");
            assert!(!style.bold, "{class} in {name}");
        }
        let removed = theme.resolve("diff.removed");
        assert_eq!(removed.fg, Some(red), "diff.removed in {name}");
        assert!(!removed.reverse && !removed.bold, "diff.removed in {name}");
        for class in ["diff.added", "diff.context", "diff.context.marker"] {
            assert_eq!(
                theme.resolve(class),
                Default::default(),
                "{class} in {name}"
            );
        }
        let hunk = theme.resolve("diff.hunk");
        assert!(hunk.fg.is_some() && !hunk.reverse, "diff.hunk in {name}");
        let meta = theme.resolve("diff.meta");
        assert!(meta.bold && !meta.reverse, "diff.meta in {name}");
    }
}

#[test]
fn a_results_link_run_has_no_underline_and_keeps_a_colour_in_both_themes() {
    for theme in [dark(), light()] {
        assert!(ELEMENT_CLASSES.contains(&"results.link"));
        let run = theme.resolve_run("results.link", true);
        assert_eq!(run.underline, Underline::None, "{}", theme.name());
        assert!(run.fg.is_some(), "{}", theme.name());
        assert_eq!(run, theme.resolve("results.link"));
    }
}

#[test]
fn a_user_theme_may_underline_the_results_link() {
    let user = Theme::from_toml("[classes.\"results.link\"]\nunderline = \"single\"\n").unwrap();
    assert_eq!(
        user.resolve_run("results.link", true).underline,
        Underline::Single
    );
}

/// The parts of a drawn diagram are classes of the vocabulary, each told
/// from plain text, and a box from its label and from the lines between
/// boxes, in both themes.
#[test]
fn the_parts_of_a_diagram_are_told_apart() {
    for theme in [dark(), light()] {
        let style = |class: &str| {
            assert!(ELEMENT_CLASSES.contains(&class), "{class}");
            theme.resolve(class)
        };
        for class in [
            "diagram.node",
            "diagram.edge",
            "diagram.label",
            "diagram.group",
        ] {
            let name = theme.name();
            assert_ne!(style(class), theme.resolve("text"), "{class} in {name}");
        }
        assert_ne!(style("diagram.node"), style("diagram.label"));
        assert_ne!(style("diagram.node"), style("diagram.edge"));
    }
}

#[test]
fn formulas_have_classes_of_their_own_in_both_themes() {
    for class in ["math.inline", "math.block"] {
        assert!(ELEMENT_CLASSES.contains(&class), "{class}");
        for theme in [dark(), light()] {
            let style = theme.resolve(class);
            assert_ne!(style, Default::default(), "{class} in {}", theme.name());
        }
    }
}
