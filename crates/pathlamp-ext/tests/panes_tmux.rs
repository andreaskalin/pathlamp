//! The tmux pane list, the pure part (ext 3, send-panes-tmux): the
//! list call `tmux list-panes -s -F FORMAT`, whose fields are separated
//! and whose records are ended by a marker made new for each call, and
//! the parser that cuts tmux's output at that marker into panes made
//! safe as zellij's are. A directory's name, a title and a window's name
//! are free text: text holding separators, line breaks or `%7` must not
//! make up a row with another pane's id.
//!
//! The tests do not know the format's layout: they read it from the
//! call and print, for each pane, the format with each `#{name}`
//! replaced by the pane's field, then a line feed, as tmux does.

use std::path::Path;

use pathlamp_ext::panes::{
    LIMIT, Pane, Unreadable, Verdict, check, find, order, parse_tmux, parse_zellij, rows,
    tmux_list_call, tmux_marker,
};
use pathlamp_ext::send::Input;
use proptest::prelude::*;
use serde_json::json;

/// One pane as tmux knows it: the fields the format asks for.
#[derive(Debug, Clone)]
struct Fields {
    id: String,
    dead: bool,
    command: String,
    path: String,
    title: String,
    window: String,
}

impl Fields {
    fn new(id: &str, command: &str, path: &str, title: &str, window: &str) -> Fields {
        Fields {
            id: id.to_owned(),
            dead: false,
            command: command.to_owned(),
            path: path.to_owned(),
            title: title.to_owned(),
            window: window.to_owned(),
        }
    }

    /// What `#{name}` is for this pane; empty for a field it does not
    /// have, as tmux prints an unknown one.
    fn field(&self, name: &str) -> &str {
        match name {
            "pane_id" => &self.id,
            "pane_dead" if self.dead => "1",
            "pane_dead" => "0",
            "pane_current_command" => &self.command,
            "pane_current_path" => &self.path,
            "pane_title" => &self.title,
            "window_name" => &self.window,
            _ => "",
        }
    }
}

/// The `-F` argument of the list call made with `digits`.
fn format_of(digits: u64) -> String {
    let call = tmux_list_call(digits);
    assert_eq!(call.argv.len(), 5, "{:?}", call.argv);
    call.argv[4].clone()
}

/// `format` with each `#{name}` replaced by the pane's field. Any other
/// `#` would be tmux's format syntax, which the list does not need.
fn expand(format: &str, pane: &Fields) -> String {
    let mut out = String::new();
    let mut rest = format;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        let inner = rest[at..]
            .strip_prefix("#{")
            .unwrap_or_else(|| panic!("only #{{name}} is expected in {format:?}"));
        let end = inner
            .find('}')
            .unwrap_or_else(|| panic!("an open #{{ in {format:?}"));
        let name = &inner[..end];
        assert!(
            !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{name:?} in {format:?}"
        );
        out.push_str(pane.field(name));
        rest = &inner[end + 1..];
    }
    out.push_str(rest);
    out
}

/// One record as tmux prints it: the format expanded, a line feed.
fn record(format: &str, pane: &Fields) -> String {
    format!("{}\n", expand(format, pane))
}

/// What `tmux list-panes -s -F FORMAT` prints for `panes`.
fn printed(digits: u64, panes: &[Fields]) -> String {
    let format = format_of(digits);
    panes.iter().map(|pane| record(&format, pane)).collect()
}

fn parse(text: &str, digits: u64, own: Option<&str>) -> Result<Vec<Pane>, Unreadable> {
    parse_tmux(text.as_bytes(), digits, own)
}

/// The pane `fields` gives, its strings made safe as zellij's are: what
/// the zellij parser makes of the same strings, with tmux's id.
fn made_safe(fields: &Fields) -> Pane {
    let list = json!([{
        "id": 1,
        "pane_command": fields.command,
        "pane_cwd": fields.path,
        "title": fields.title,
        "tab_name": fields.window,
    }]);
    let mut pane = parse_zellij(list.to_string().as_bytes(), None)
        .expect("a list zellij could print")
        .remove(0);
    pane.id = fields.id.clone();
    pane
}

fn ids(panes: &[Pane]) -> Vec<&str> {
    panes.iter().map(|pane| pane.id.as_str()).collect()
}

/// Whether `id` is `%N`, N one or more ASCII digits.
fn is_tmux_id(id: &str) -> bool {
    id.strip_prefix('%')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A piece of a field's text: a character, or text near the call's
/// marker and the shapes of a record.
#[derive(Debug, Clone)]
enum Bit {
    Char(char),
    /// The call's own marker; only where any text is allowed.
    Marker,
    /// The marker without its last character.
    Head,
    /// The marker without its first character.
    Tail,
    /// The marker of another call.
    Other(u64),
    /// `%N`.
    Id(u32),
    Text(&'static str),
}

fn resolve(bits: &[Bit], digits: u64) -> String {
    let marker = tmux_marker(digits);
    let mut text = String::new();
    for bit in bits {
        match bit {
            Bit::Char(c) => text.push(*c),
            Bit::Marker => text.push_str(&marker),
            Bit::Head => {
                let mut head = marker.clone();
                head.pop();
                text.push_str(&head);
            }
            Bit::Tail => text.extend(marker.chars().skip(1)),
            Bit::Other(other) => text.push_str(&tmux_marker(*other)),
            Bit::Id(n) => text.push_str(&format!("%{n}")),
            Bit::Text(t) => text.push_str(t),
        }
    }
    text
}

fn interesting_char() -> impl Strategy<Value = char> {
    prop_oneof![
        3 => any::<char>(),
        1 => prop::sample::select(vec![
            '\u{1b}', '\r', '\n', '\t', '\u{7f}', '\u{9b}', '\u{0}', '\u{7}', '\u{202e}',
            '\u{2066}', '\u{e0041}', '%', '#', '{', '}', ' ', 'é', '0', '1', 'f',
        ]),
    ]
}

/// The bits of a field's text that is not the call's marker.
fn bit() -> impl Strategy<Value = Bit> {
    prop_oneof![
        6 => interesting_char().prop_map(Bit::Char),
        1 => Just(Bit::Head),
        1 => Just(Bit::Tail),
        1 => any::<u64>().prop_map(Bit::Other),
        1 => (0u32..20).prop_map(Bit::Id),
        1 => prop::sample::select(vec!["\n%7", "\t", "\n", "0", "1", "\r\n"]).prop_map(Bit::Text),
    ]
}

fn bits() -> impl Strategy<Value = Vec<Bit>> {
    prop::collection::vec(bit(), 0..24)
}

/// A pane's text fields, as bits, and whether it is dead.
type Drawn = (bool, Vec<Bit>, Vec<Bit>, Vec<Bit>, Vec<Bit>);

fn drawn() -> impl Strategy<Value = Drawn> {
    (prop::bool::weighted(0.2), bits(), bits(), bits(), bits())
}

/// The panes of `drawn`, `%N` with N growing by 1 to 3 from pane to
/// pane, their text resolved for `digits`.
fn panes_of(drawn: &[Drawn], digits: u64, gaps: &[u32]) -> Vec<Fields> {
    let mut n = 0;
    drawn
        .iter()
        .zip(gaps.iter().cycle())
        .map(|((dead, command, path, title, window), gap)| {
            n += gap;
            Fields {
                id: format!("%{n}"),
                dead: *dead,
                command: resolve(command, digits),
                path: resolve(path, digits),
                title: resolve(title, digits),
                window: resolve(window, digits),
            }
        })
        .collect()
}

fn holds_marker(pane: &Fields, digits: u64) -> bool {
    let marker = tmux_marker(digits);
    [&pane.command, &pane.path, &pane.title, &pane.window]
        .iter()
        .any(|text| text.contains(&marker))
}

// Criterion 1: text in a pane cannot forge a row.

proptest! {
    #[test]
    fn the_parser_gives_back_exactly_the_live_panes_that_are_not_the_viewer_s_made_safe(
        digits in any::<u64>(),
        drawn in prop::collection::vec(drawn(), 0..8),
        gaps in prop::collection::vec(1u32..4, 1..4),
        own in prop::option::of(any::<prop::sample::Index>()),
    ) {
        let panes = panes_of(&drawn, digits, &gaps);
        prop_assume!(!panes.iter().any(|pane| holds_marker(pane, digits)));
        let own = own
            .filter(|_| !panes.is_empty())
            .map(|index| panes[index.index(panes.len())].id.clone());
        let want: Vec<Pane> = panes
            .iter()
            .filter(|pane| !pane.dead && Some(&pane.id) != own.as_ref())
            .map(made_safe)
            .collect();
        let text = printed(digits, &panes);
        prop_assert_eq!(parse(&text, digits, own.as_deref()), Ok(want), "{:?}", text);
    }
}

#[test]
fn a_title_holding_a_line_break_and_another_pane_s_id_changes_nothing() {
    let digits = 0x0123_4567_89ab_cdef;
    let marker = tmux_marker(digits);
    let mut head = marker.clone();
    head.pop();
    let forged = format!("x\n%9{head}0{head}claude{head}/{head}t{head}w{head}\n%9");
    let panes = [
        Fields::new("%1", "bash", "/srv/a\tb\n%7", &forged, "w\n%8"),
        Fields::new("%2", "claude", "/srv", "claude", "agents"),
    ];
    let listed = parse(&printed(digits, &panes), digits, None).unwrap();
    assert_eq!(ids(&listed), ["%1", "%2"]);
    assert_eq!(listed, [made_safe(&panes[0]), made_safe(&panes[1])]);
}

#[test]
fn text_holding_the_marker_of_another_call_is_text() {
    let digits = 7;
    let other = tmux_marker(8);
    let panes = [Fields::new(
        "%1",
        &format!("a{other}b"),
        &other,
        &format!("{other}%2{other}"),
        "w",
    )];
    let listed = parse(&printed(digits, &panes), digits, None).unwrap();
    assert_eq!(listed, [made_safe(&panes[0])]);
}

// Criterion 2: any text gives panes or an error, never a panic, and
// every pane has an id `%N`.

/// Bits of any text, the call's own marker among them.
fn any_bit() -> impl Strategy<Value = Bit> {
    prop_oneof![
        4 => bit(),
        2 => Just(Bit::Marker),
        1 => prop::sample::select(vec!["%3", "%", "0", "1", "\n", "%x", "-1"]).prop_map(Bit::Text),
    ]
}

proptest! {
    #[test]
    fn any_text_gives_panes_whose_ids_are_percent_n_or_an_error(
        digits in any::<u64>(),
        text in prop::collection::vec(any_bit(), 0..80),
        own in prop::option::of((0u32..6).prop_map(|n| format!("%{n}"))),
    ) {
        let text = resolve(&text, digits);
        if let Ok(panes) = parse(&text, digits, own.as_deref()) {
            for pane in &panes {
                prop_assert!(is_tmux_id(&pane.id), "{:?} from {:?}", pane.id, text);
                prop_assert!(own.as_deref() != Some(pane.id.as_str()), "own pane from {:?}", text);
            }
        }
    }

    #[test]
    fn any_bytes_give_panes_or_an_error_and_never_a_panic(
        digits in any::<u64>(),
        bytes in prop::collection::vec(any::<u8>(), 0..200),
    ) {
        let _ = parse_tmux(&bytes, digits, Some("%1"));
    }

    #[test]
    fn output_cut_anywhere_but_at_the_end_of_a_record_is_an_error_and_gives_no_pane(
        digits in any::<u64>(),
        drawn in prop::collection::vec(drawn(), 1..5),
        cut in any::<prop::sample::Index>(),
    ) {
        let mut panes = panes_of(&drawn, digits, &[1]);
        for pane in &mut panes {
            pane.dead = false;
        }
        prop_assume!(!panes.iter().any(|pane| holds_marker(pane, digits)));
        let format = format_of(digits);
        let records: Vec<String> = panes.iter().map(|pane| record(&format, pane)).collect();
        let text = records.concat();
        let at = cut.index(text.len() + 1);
        // A record ends at its marker, or after the line feed tmux
        // prints after it.
        let mut ends = vec![(0, 0)];
        let mut end = 0;
        for (k, record) in records.iter().enumerate() {
            end += record.len();
            ends.push((end - 1, k + 1));
            ends.push((end, k + 1));
        }
        let result = parse_tmux(&text.as_bytes()[..at], digits, None);
        match ends.iter().find(|(end, _)| *end == at) {
            Some((_, k)) => {
                let want: Vec<Pane> = panes[..*k].iter().map(made_safe).collect();
                prop_assert_eq!(result, Ok(want), "cut at {} of {:?}", at, text);
            }
            None => prop_assert!(result.is_err(), "cut at {} of {:?}: {:?}", at, text, result),
        }
    }

    #[test]
    fn a_record_with_one_field_more_or_less_makes_the_whole_output_unreadable(
        digits in any::<u64>(),
        drawn in prop::collection::vec(drawn(), 1..5),
        which in any::<prop::sample::Index>(),
        field in 0usize..4,
        more in any::<bool>(),
    ) {
        let mut panes = panes_of(&drawn, digits, &[1]);
        for pane in &mut panes {
            pane.dead = false;
        }
        prop_assume!(!panes.iter().any(|pane| holds_marker(pane, digits)));
        let marker = tmux_marker(digits);
        let text = if more {
            let pane = &mut panes[which.index(drawn.len())];
            let text = [&mut pane.command, &mut pane.path, &mut pane.title, &mut pane.window]
                .into_iter()
                .nth(field)
                .unwrap();
            text.push_str(&marker);
            text.push('x');
            printed(digits, &panes)
        } else {
            let text = printed(digits, &panes);
            let count = text.matches(&marker).count();
            let skip = which.index(count);
            let (at, _) = text.match_indices(&marker).nth(skip).unwrap();
            let less = format!("{}{}", &text[..at], &text[at + marker.len()..]);
            // What stood on either side of the marker can make up a new
            // one, and the record then has its fields again.
            prop_assume!(less.matches(&marker).count() == count - 1);
            less
        };
        prop_assert!(parse(&text, digits, None).is_err(), "{:?}", text);
    }
}

#[test]
fn a_line_after_the_last_record_or_a_short_record_makes_the_output_unreadable() {
    let digits = 42;
    let marker = tmux_marker(digits);
    let panes = [Fields::new("%1", "bash", "/", "t", "w")];
    let text = printed(digits, &panes);
    for broken in [
        format!("{text}garbage\n"),
        format!("{text}%9{marker}\n"),
        format!("{text}%9{marker}0{marker}\n"),
        format!("{text}\n"),
        "garbage\n".to_owned(),
        format!("{marker}\n"),
    ] {
        assert!(parse(&broken, digits, None).is_err(), "{broken:?}");
    }
}

#[test]
fn an_empty_output_is_an_empty_list() {
    assert_eq!(parse("", 1, None), Ok(Vec::new()));
}

#[test]
fn an_id_that_is_not_percent_n_makes_the_whole_output_unreadable() {
    let digits = 3;
    for id in [
        "3",
        "%",
        "%x",
        "%3 ",
        " %3",
        "terminal_3",
        "-1",
        "%-1",
        "%3%4",
        "",
        "%\u{ff13}",
        "%3\t",
    ] {
        let panes = [
            Fields::new("%1", "bash", "/", "a", "w"),
            Fields::new(id, "claude", "/", "b", "w"),
            Fields::new("%2", "bash", "/", "c", "w"),
        ];
        assert!(
            parse(&printed(digits, &panes), digits, None).is_err(),
            "{id:?}"
        );
    }
}

#[test]
fn output_over_1_mib_is_too_long() {
    let digits = 9;
    let base = printed(digits, &[Fields::new("%1", "bash", "/", "", "w")]).len();
    let at_limit = [Fields::new(
        "%1",
        "bash",
        "/",
        &"x".repeat(LIMIT - base),
        "w",
    )];
    let text = printed(digits, &at_limit);
    assert_eq!(text.len(), LIMIT);
    let listed = parse(&text, digits, None).unwrap();
    assert_eq!(ids(&listed), ["%1"]);
    assert_eq!(listed[0].title, "x".repeat(60));
    let over = [Fields::new(
        "%1",
        "bash",
        "/",
        &"x".repeat(LIMIT - base + 1),
        "w",
    )];
    assert_eq!(
        parse(&printed(digits, &over), digits, None),
        Err(Unreadable::TooLong)
    );
}

#[test]
fn dead_panes_and_the_viewer_s_own_are_left_out() {
    let digits = 11;
    let mut dead = Fields::new("%4", "claude", "/srv", "gone", "agents");
    dead.dead = true;
    let panes = [
        Fields::new("%0", "bash", "/srv", "bash", "0"),
        Fields::new("%1", "pathlamp", "/srv", "me", "0"),
        dead,
        Fields::new("%3", "claude", "/srv", "✳ Review", "agents"),
    ];
    let text = printed(digits, &panes);
    assert_eq!(
        ids(&parse(&text, digits, Some("%1")).unwrap()),
        ["%0", "%3"]
    );
    assert_eq!(
        ids(&parse(&text, digits, None).unwrap()),
        ["%0", "%1", "%3"]
    );
}

#[test]
fn the_window_name_is_the_tab_and_each_field_lands_where_it_belongs() {
    let digits = 5;
    let panes = [Fields::new(
        "%7",
        "claude",
        "/home/r/project",
        "✳ Orchestrator",
        "agents",
    )];
    assert_eq!(
        parse(&printed(digits, &panes), digits, None).unwrap(),
        [Pane {
            id: "%7".to_owned(),
            command: "claude".to_owned(),
            directory: "/home/r/project".to_owned(),
            title: "✳ Orchestrator".to_owned(),
            tab: "agents".to_owned(),
        }]
    );
}

// Criterion 7: a title is made safe.

#[test]
fn an_escape_in_a_title_becomes_visible_characters_and_the_title_is_cut_to_60() {
    let digits = 6;
    let panes = [
        Fields::new(
            "%1",
            "a\u{1b}[31mb",
            "/srv/\u{202e}x",
            "\u{1b}]0;x\u{7}claude",
            "t\r\n2",
        ),
        Fields::new("%2", "bash", "/", &"é".repeat(100), "w"),
    ];
    let listed = parse(&printed(digits, &panes), digits, None).unwrap();
    assert_eq!(listed[0].title, "^[]0;x^Gclaude");
    assert_eq!(listed[0].command, "a^[[31mb");
    assert!(
        !listed[0].directory.contains('\u{202e}'),
        "{:?}",
        listed[0].directory
    );
    assert!(!listed[0].tab.contains(['\r', '\n']), "{:?}", listed[0].tab);
    assert!(
        listed[1].title.chars().count() <= 60,
        "{:?}",
        listed[1].title
    );
    assert_eq!(listed, [made_safe(&panes[0]), made_safe(&panes[1])]);
}

// Criterion 3: the marker, new for each call, in the one `-F` argument.

#[test]
fn the_marker_is_16_hexadecimal_digits_between_two_fixed_characters() {
    let mut ends = None;
    for digits in [0, 1, 0xdead_beef, u64::MAX, 0x0123_4567_89ab_cdef] {
        let marker = tmux_marker(digits);
        let chars: Vec<char> = marker.chars().collect();
        assert_eq!(chars.len(), 18, "{marker:?}");
        let inner: String = chars[1..17].iter().collect();
        assert_eq!(inner, format!("{digits:016x}"), "{marker:?}");
        for c in [chars[0], chars[17]] {
            assert!(
                !c.is_ascii_hexdigit() && !c.is_control() && !"#{}".contains(c),
                "{marker:?}"
            );
        }
        let these = (chars[0], chars[17]);
        assert_eq!(*ends.get_or_insert(these), these, "{marker:?}");
    }
    assert_ne!(tmux_marker(1), tmux_marker(2));
}

#[test]
fn the_list_call_is_list_panes_of_the_own_session_with_the_marker_in_its_one_format_argument() {
    let call = tmux_list_call(0xfeed);
    assert_eq!(call.argv[..4], ["tmux", "list-panes", "-s", "-F"]);
    assert_eq!(call.argv.len(), 5, "{:?}", call.argv);
    assert_eq!(call.input, Input::Nothing);
    assert!(!call.cleanup);
    let format = &call.argv[4];
    assert!(format.contains(&tmux_marker(0xfeed)), "{format:?}");
    for field in [
        "#{pane_id}",
        "#{pane_dead}",
        "#{pane_current_command}",
        "#{pane_current_path}",
        "#{pane_title}",
        "#{window_name}",
    ] {
        assert!(format.contains(field), "{field} not in {format:?}");
    }
    assert!(!format.contains('\n'), "{format:?}");
}

#[test]
fn two_calls_with_other_digits_have_other_markers_and_read_only_their_own_output() {
    let (a, b) = (format_of(1), format_of(2));
    assert_ne!(a, b);
    let panes = [Fields::new("%1", "bash", "/", "t", "w")];
    let text = printed(1, &panes);
    assert_eq!(ids(&parse(&text, 1, None).unwrap()), ["%1"]);
    assert!(parse(&text, 2, None).is_err(), "{text:?}");
}

// Criteria 5 to 7: a tmux id is found, checked and ordered as a zellij
// id is, and never stands for another tool's pane.

fn pane(id: &str, command: &str, directory: &str, title: &str) -> Pane {
    Pane {
        id: id.to_owned(),
        command: command.to_owned(),
        directory: directory.to_owned(),
        title: title.to_owned(),
        tab: "0".to_owned(),
    }
}

fn listed() -> Vec<Pane> {
    vec![
        pane("%3", "claude", "/srv", "✳ Orchestrator"),
        pane("%0", "bash", "/srv", "claude"),
    ]
}

#[test]
fn find_takes_a_listed_percent_n_and_nothing_of_another_tool() {
    let panes = listed();
    assert_eq!(find(&panes, "%3"), Some(&panes[0]));
    assert_eq!(find(&panes, "%0"), Some(&panes[1]));
    assert_eq!(find(&panes, "%9"), None);
    assert_eq!(find(&panes, "%30"), None);
    assert_eq!(find(&panes, "terminal_3"), None);
    let zellij = vec![pane("terminal_3", "claude", "/srv", "a")];
    assert_eq!(find(&zellij, "%3"), None);
}

#[test]
fn the_check_of_a_tmux_pane_is_ready_gone_or_changed() {
    assert_eq!(check(&listed(), "%3", Some("claude")), Verdict::Ready);
    assert_eq!(check(&listed(), "%3", None), Verdict::Ready);
    assert_eq!(check(&listed(), "%9", Some("claude")), Verdict::Gone);
    assert_eq!(check(&listed(), "%9", None), Verdict::Gone);
    assert_eq!(
        check(&listed(), "%0", Some("claude")),
        Verdict::Changed {
            recorded: "claude".to_owned(),
            now: "bash".to_owned(),
        }
    );
}

#[test]
fn tmux_panes_are_ordered_agents_first_then_under_the_root_then_by_id_as_a_number() {
    let mut panes = vec![
        pane("%10", "bash", "/srv", "a"),
        pane("%2", "bash", "/srv", "b"),
        pane("%11", "bash", "/home/r/project/sub", "c"),
        pane("%0", "bash", "/srv", "claude"),
        pane("%7", "claude", "/srv", "bash"),
    ];
    order(&mut panes, Path::new("/home/r/project"));
    assert_eq!(ids(&panes), ["%7", "%11", "%0", "%2", "%10"]);
}

#[test]
fn a_tmux_pane_s_row_starts_with_its_id_and_the_paired_one_is_marked() {
    let panes = listed();
    let plain = rows(&panes, None, None);
    let marked = rows(&panes, Some("%3"), None);
    assert_eq!(plain.len(), 3, "{plain:?}");
    for (line, id) in plain[1..].iter().zip(["%3", "%0"]) {
        let rest = line.strip_prefix(id);
        assert!(
            rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit())),
            "{line:?}"
        );
    }
    assert_ne!(plain[1], marked[1]);
    assert_eq!(plain[2], marked[2]);
}

// Mutation survivors of ext 3: the end of the last record.

#[test]
fn the_last_record_may_lack_its_final_line_feed_whatever_the_number_of_records() {
    let digits = 0x1234;
    let all = [
        Fields::new("%1", "claude", "/a", "one", "w1"),
        Fields::new("%2", "bash", "/b", "two", "w2"),
        Fields::new("%3", "vim", "/c", "three", "w3"),
    ];
    for count in 1..=3 {
        let text = printed(digits, &all[..count]);
        let cut = text.strip_suffix('\n').unwrap();
        let panes = parse(cut, digits, None).unwrap();
        assert_eq!(ids(&panes), ["%1", "%2", "%3"][..count], "{count}");
        assert_eq!(panes[count - 1].tab, format!("w{count}"));
    }
}

#[test]
fn a_record_before_the_last_must_end_in_a_line_feed() {
    let digits = 0x1234;
    let two = [
        Fields::new("%1", "claude", "/a", "one", "w1"),
        Fields::new("%2", "bash", "/b", "two", "w2"),
    ];
    let text = printed(digits, &two);
    let first_end = text.find('\n').unwrap();
    let broken = format!("{}{}", &text[..first_end], &text[first_end + 1..]);
    assert_eq!(parse(&broken, digits, None), Err(Unreadable::NotExpected));
}
