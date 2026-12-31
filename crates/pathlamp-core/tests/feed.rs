//! `keys.feed`, through `Session::dispatch`. The shipped `vi`
//! profile binds `g g` and `j` but not bare `g`; the `view.*` commands
//! it binds to do not exist yet, so their dispatch reports `-32601`.

use pathlamp_command::{CommandSpec, Layer, RegisterError, Registry, Stability, code};
use pathlamp_core::Session;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, JsonSchema)]
struct ScrollParams {
    #[serde(default, rename = "unit")]
    _unit: Option<String>,
    #[serde(default, rename = "count")]
    _count: Option<i64>,
}

#[derive(Serialize, JsonSchema)]
struct Empty {}

/// `test.scroll`, standing in for `view.scroll` (registered by the tui,
/// not the core): a command with a `count` parameter.
fn scroll(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new("test.scroll", Layer::View, Stability::Internal, "Scrolls."),
        |_: ScrollParams| Ok::<_, pathlamp_command::Error>(Empty {}),
    )
}

fn feed(session: &mut Session, params: Value) -> Vec<Value> {
    let result = session.dispatch("keys.feed", params).unwrap();
    result["dispatched"].as_array().unwrap().clone()
}

fn commands(dispatched: &[Value]) -> Vec<&str> {
    dispatched
        .iter()
        .map(|d| d["command"].as_str().unwrap())
        .collect()
}

fn bind(session: &mut Session, keys: &str, command: &str) {
    session
        .dispatch(
            "keys.bind",
            json!({"context": "document", "keys": keys, "command": command}),
        )
        .unwrap();
}

#[test]
fn g_g_dispatches_its_bound_command() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "g g"}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
    assert_eq!(dispatched[0]["error"]["code"], code::UNKNOWN_METHOD);
    assert_eq!(dispatched[0]["error"]["data"]["kind"], "rpc.unknown_method");
}

#[test]
fn a_bare_prefix_dispatches_nothing() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
}

#[test]
fn a_pending_prefix_is_continued_by_the_next_feed() {
    let mut session = Session::new();
    feed(&mut session, json!({"keys": "g"}));
    let dispatched = feed(&mut session, json!({"keys": "g"}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
}

#[test]
fn wait_lets_a_bare_prefix_time_out_with_nothing_dispatched() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "g", "wait": true})).is_empty());
    // The timeout cleared the pending `g`: another `g` starts afresh.
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
}

#[test]
fn wait_resolves_a_binding_that_is_also_a_prefix() {
    let mut session = Session::new();
    bind(&mut session, "g", "view.goto target=top");
    assert!(feed(&mut session, json!({"keys": "g"})).is_empty());
    let mut session = Session::new();
    bind(&mut session, "g", "view.goto target=top");
    let dispatched = feed(&mut session, json!({"keys": "g", "wait": true}));
    assert_eq!(commands(&dispatched), ["view.goto target=top"]);
}

#[test]
fn a_count_is_passed_as_the_count_parameter() {
    let mut session = Session::with_extensions(&[scroll]);
    bind(&mut session, "j", "test.scroll unit=line");
    let dispatched = feed(&mut session, json!({"keys": "5 j"}));
    assert_eq!(commands(&dispatched), ["test.scroll count=5 unit=line"]);
}

#[test]
fn a_count_multiplies_a_bound_count() {
    let mut session = Session::with_extensions(&[scroll]);
    bind(&mut session, "k", "test.scroll unit=line count=-1");
    let dispatched = feed(&mut session, json!({"keys": "5 k"}));
    assert_eq!(commands(&dispatched), ["test.scroll count=-5 unit=line"]);
}

#[test]
fn an_unbound_key_dispatches_nothing_and_succeeds() {
    let mut session = Session::new();
    assert!(feed(&mut session, json!({"keys": "z"})).is_empty());
}

#[test]
fn a_successful_dispatch_reports_its_result() {
    let mut session = Session::new();
    bind(&mut session, "z", "keys.profile name=less");
    let dispatched = feed(&mut session, json!({"keys": "z"}));
    assert_eq!(
        dispatched,
        [json!({"command": "keys.profile name=less", "result": {}})]
    );
    // Keys after it resolve against the new profile: `less` binds bare `g`.
    let dispatched = feed(&mut session, json!({"keys": "g", "wait": true}));
    assert_eq!(commands(&dispatched), ["view.goto target=line value=1"]);
}

#[test]
fn every_resolution_of_a_sequence_is_dispatched_in_order() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "j g g k"}));
    assert_eq!(
        commands(&dispatched),
        [
            "view.scroll unit=line",
            "view.goto target=line value=1",
            "view.scroll count=-1 unit=line",
        ]
    );
}

#[test]
fn a_bound_command_that_does_not_parse_is_reported_in_its_entry() {
    let mut session = Session::new();
    bind(&mut session, "z", "not a command");
    let dispatched = feed(&mut session, json!({"keys": "z"}));
    assert_eq!(commands(&dispatched), ["not a command"]);
    assert_eq!(dispatched[0]["error"]["code"], code::INVALID_PARAMS);
    assert_eq!(
        dispatched[0]["error"]["data"]["kind"],
        "keys.invalid_command"
    );
}

#[test]
fn malformed_notation_is_minus_32602() {
    let mut session = Session::new();
    let error = session
        .dispatch("keys.feed", json!({"keys": "ctrl-"}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "keys.invalid_notation");
}

#[test]
fn pending_keys_show_the_count_and_keys_typed_so_far() {
    let mut session = Session::new();
    assert_eq!(session.pending_keys(), "");
    feed(&mut session, json!({"keys": "2"}));
    assert_eq!(session.pending_keys(), "2");
    feed(&mut session, json!({"keys": "g"}));
    assert_eq!(session.pending_keys(), "2g");
    feed(&mut session, json!({"keys": "g"}));
    assert_eq!(session.pending_keys(), "");
}

#[test]
fn char_binding_takes_the_typed_key_as_a_parameter() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "test.mark name={char}");
    let dispatched = feed(&mut session, json!({"keys": "m a"}));
    // An unregistered command, so only the substitution is tested: the
    // command string shows the filled in key, as a string.
    assert_eq!(commands(&dispatched), ["test.mark name=a"]);
    assert_eq!(dispatched[0]["error"]["code"], code::UNKNOWN_METHOD);
    // A digit stays a string.
    let dispatched = feed(&mut session, json!({"keys": "m 1"}));
    assert_eq!(commands(&dispatched), [r#"test.mark name='"1"'"#]);
}

#[test]
fn a_specific_binding_wins_over_char() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "mark.set name={char}");
    bind(&mut session, "m x", "mark.special");
    let dispatched = feed(&mut session, json!({"keys": "m x m y"}));
    assert_eq!(commands(&dispatched), ["mark.special", "mark.set name=y"]);
}

#[test]
fn effective_shows_char_as_written() {
    let mut session = Session::new();
    bind(&mut session, "m <char>", "mark.set name={char}");
    let result = session
        .dispatch("keys.effective", json!({"context": "document"}))
        .unwrap();
    assert!(result["bindings"].as_array().unwrap().iter().any(|b| {
        b["keys"] == "m <char>" && b["command"] == "mark.set name={char}" && b["origin"] == "user"
    }));
}

#[test]
fn a_count_is_dropped_for_a_command_without_a_count_parameter() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "5 q"}));
    assert_eq!(commands(&dispatched), ["session.close"]);
    assert!(dispatched[0].get("error").is_none(), "{dispatched:?}");
    assert!(session.is_closed());
}

#[test]
fn a_count_still_reaches_a_command_that_has_one() {
    let mut session = Session::with_extensions(&[scroll]);
    bind(&mut session, "j", "test.scroll unit=line");
    let dispatched = feed(&mut session, json!({"keys": "5 j"}));
    assert_eq!(commands(&dispatched), ["test.scroll count=5 unit=line"]);
    assert!(dispatched[0].get("error").is_none(), "{dispatched:?}");
}

#[test]
fn a_count_is_dropped_for_a_command_that_is_not_registered() {
    // Without a registered command there is no parameter schema to
    // consult, so no count is passed; the dispatch fails as an unknown
    // method, not as an unknown parameter.
    let mut session = Session::new();
    bind(&mut session, "z", "no.such");
    let dispatched = feed(&mut session, json!({"keys": "5 z"}));
    assert_eq!(commands(&dispatched), ["no.such"]);
    assert_eq!(dispatched[0]["error"]["code"], code::UNKNOWN_METHOD);
}

mod counts {
    use super::*;
    use pathlamp_keymap::{MAX_COUNT, load, shipped_files};
    use proptest::prelude::*;

    /// `123` as the keys `1 2 3`.
    fn digits(count: u32) -> String {
        count
            .to_string()
            .chars()
            .map(String::from)
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn shipped_commands() -> Vec<String> {
        let mut all: Vec<String> = shipped_files()
            .into_iter()
            .flat_map(|(file, text)| load(file, text).unwrap().entries)
            .map(|entry| entry.command.replace("{char}", "x"))
            .collect();
        all.sort();
        all.dedup();
        all
    }

    proptest! {
        #[test]
        fn a_typed_count_never_makes_a_shipped_command_reject_a_parameter(
            index in any::<prop::sample::Index>(),
            count in 1..=MAX_COUNT,
        ) {
            let commands = shipped_commands();
            let command = index.get(&commands);
            let mut session = Session::with_extensions(&[scroll]);
            bind(&mut session, "z", command);
            let dispatched = feed(&mut session, json!({"keys": format!("{} z", digits(count))}));
            prop_assert_eq!(dispatched.len(), 1);
            if let Some(error) = dispatched[0].get("error") {
                prop_assert_ne!(&error["kind"], "rpc.unknown_param", "{}", command);
            }
            // A command without a `count` parameter received none.
            let ran = dispatched[0]["command"].as_str().unwrap();
            let has_count = session
                .registry()
                .commands()
                .find(|c| ran.starts_with(&format!("{} ", c.name())) || ran == c.name())
                .is_some_and(|c| c.params_schema()["properties"].get("count").is_some());
            if !has_count && !command.contains("count=") {
                prop_assert!(!ran.contains("count="), "{}", ran);
            }
        }
    }
}

#[test]
fn the_base_keys_down_and_q_dispatch_their_commands() {
    let mut session = Session::new();
    let dispatched = feed(&mut session, json!({"keys": "down"}));
    assert_eq!(commands(&dispatched), ["view.scroll unit=line"]);
    let dispatched = feed(&mut session, json!({"keys": "q"}));
    assert_eq!(commands(&dispatched), ["session.close"]);
}

mod vi_profile {
    use super::*;

    fn fed(keys: &str) -> Vec<String> {
        let mut session = Session::new();
        session
            .dispatch("keys.profile", json!({"name": "vi"}))
            .unwrap();
        let dispatched = feed(&mut session, json!({"keys": keys}));
        commands(&dispatched)
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn j_scrolls_a_line() {
        assert_eq!(fed("j"), ["view.scroll unit=line"]);
    }

    #[test]
    fn g_and_g_g_resolve_to_goto_line() {
        assert_eq!(fed("g g"), ["view.goto target=line value=1"]);
        assert_eq!(fed("G"), ["view.goto target=line"]);
        // A typed count reaches `view.goto` only where it is registered
        // (P8); that is tested in pathlamp-tui's motions tests.
    }

    #[test]
    fn ctrl_z_suspends() {
        assert_eq!(fed("ctrl-z"), ["term.suspend"]);
    }

    #[test]
    fn f_shows_hints_and_l_goes_forward() {
        assert_eq!(fed("f"), ["hints.show"]);
        assert_eq!(fed("L"), ["nav.forward"]);
    }

    #[test]
    fn links_step_with_tab_and_both_spellings_of_previous() {
        assert_eq!(fed("tab"), ["view.goto direction=next target=link"]);
        assert_eq!(fed("F"), ["view.goto direction=prev target=link"]);
        assert_eq!(fed("shift-tab"), ["view.goto direction=prev target=link"]);
    }

    #[test]
    fn slash_and_f_in_the_document_are_search_and_hints() {
        assert_eq!(fed("/"), ["prompt.open direction=forward kind=search"]);
        assert_eq!(fed("f"), ["hints.show"]);
    }
}

mod emacs_profile {
    use super::*;

    fn fed(keys: &str) -> Vec<String> {
        let mut session = Session::new();
        session
            .dispatch("keys.profile", json!({"name": "emacs"}))
            .unwrap();
        let dispatched = feed(&mut session, json!({"keys": keys}));
        commands(&dispatched)
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn o_shows_hints() {
        assert_eq!(fed("o"), ["hints.show"]);
    }

    #[test]
    fn l_goes_back_and_capital_l_forward() {
        assert_eq!(fed("l"), ["nav.back"]);
        assert_eq!(fed("L"), ["nav.forward"]);
    }

    #[test]
    fn links_step_with_tab_and_both_spellings_of_previous() {
        assert_eq!(fed("tab"), ["view.goto direction=next target=link"]);
        assert_eq!(fed("F"), ["view.goto direction=prev target=link"]);
        assert_eq!(fed("shift-tab"), ["view.goto direction=prev target=link"]);
    }

    #[test]
    fn ctrl_s_is_not_bound() {
        assert!(fed("ctrl-s").is_empty());
    }

    #[test]
    fn r_redraws_and_is_not_navigation() {
        assert_eq!(fed("r"), ["view.redraw"]);
    }

    #[test]
    fn capital_g_goes_to_a_line_and_bare_g_is_unbound() {
        assert_eq!(fed("G"), ["view.goto target=line"]);
        assert!(fed("g").is_empty());
        assert_eq!(fed("ctrl-z"), ["term.suspend"]);
    }

    #[test]
    fn n_searches_on_and_p_is_unbound() {
        assert_eq!(fed("n"), ["search.next"]);
        assert!(fed("p").is_empty());
    }
}

mod less_profile {
    use super::*;

    fn fed(keys: &str) -> Vec<String> {
        let mut session = Session::new();
        session
            .dispatch("keys.profile", json!({"name": "less"}))
            .unwrap();
        let dispatched = feed(&mut session, json!({"keys": keys}));
        commands(&dispatched)
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn y_scrolls_a_line_up_and_space_and_f_a_page_down() {
        assert_eq!(fed("y"), ["view.scroll count=-1 unit=line"]);
        assert_eq!(fed("space"), ["view.scroll unit=page"]);
        assert_eq!(fed("f"), ["view.scroll unit=page"]);
        assert_eq!(fed("enter"), ["view.scroll unit=line"]);
    }

    #[test]
    fn ampersand_asks_which_lines_to_show() {
        assert_eq!(fed("&"), ["prompt.open kind=lines"]);
    }

    #[test]
    fn marks_are_set_and_jumped_to_by_letter_or_digit() {
        assert_eq!(fed("m a"), ["mark.set name=a"]);
        assert_eq!(fed("' a"), ["mark.jump name=a"]);
        assert_eq!(fed("m 7"), [r#"mark.set name='"7"'"#]);
    }

    #[test]
    fn esc_u_clears_the_search_and_a_lone_esc_ends_the_choice_of_a_link() {
        assert_eq!(fed("esc u"), ["view.clear_link", "search.clear"]);
        let mut session = Session::new();
        session
            .dispatch("keys.profile", json!({"name": "less"}))
            .unwrap();
        let dispatched = feed(&mut session, json!({"keys": "esc", "wait": true}));
        assert_eq!(commands(&dispatched), ["view.clear_link"]);
    }

    #[test]
    fn ctrl_z_suspends_v_is_the_editor_and_z_is_unbound() {
        assert_eq!(fed("ctrl-z"), ["term.suspend"]);
        assert_eq!(fed("v"), ["user.open_editor"]);
        assert!(fed("z").is_empty());
    }
}
