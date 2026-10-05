//! `prompt.edit`: emacs-style editing of the prompt's single line,
//! through the command dispatcher.

use codeless_core::Session;
use codeless_tui::{PromptKind, PromptState};
use serde_json::{Value, json};

fn session() -> Session {
    Session::with_extensions(&[codeless_tui::register])
}

fn edit(session: &mut Session, params: Value) -> Value {
    session.dispatch("prompt.edit", params).unwrap()
}

fn act(session: &mut Session, action: &str) -> Value {
    edit(session, json!({ "action": action }))
}

fn act_dir(session: &mut Session, action: &str, direction: &str) -> Value {
    edit(session, json!({ "action": action, "direction": direction }))
}

fn insert(session: &mut Session, text: &str) -> Value {
    edit(session, json!({ "action": "insert", "text": text }))
}

fn state(session: &mut Session) -> &mut PromptState {
    session.state_mut::<PromptState>().unwrap()
}

#[test]
fn insert_move_words_back_and_kill_forward() {
    let mut s = session();
    insert(&mut s, "nav.back");
    act_dir(&mut s, "move_word", "back");
    act_dir(&mut s, "move_word", "back");
    let result = act_dir(&mut s, "kill_line", "forward");
    assert_eq!(result["text"], "");
    assert_eq!(result["cursor"], 0);
    assert_eq!(state(&mut s).text(), "");
    assert_eq!(state(&mut s).cursor(), 0);
}

#[test]
fn kill_line_forward_keeps_the_text_before_the_cursor() {
    let mut s = session();
    insert(&mut s, "view goto top");
    act_dir(&mut s, "move_word", "back");
    let result = act_dir(&mut s, "kill_line", "forward");
    assert_eq!(result["text"], "view goto ");
    assert_eq!(result["cursor"], 10);
}

#[test]
fn kill_line_then_yank_restores_the_text_at_the_cursor() {
    let mut s = session();
    insert(&mut s, "view goto top");
    act_dir(&mut s, "move_word", "back");
    act_dir(&mut s, "kill_line", "forward");
    let result = act(&mut s, "yank");
    assert_eq!(result["text"], "view goto top");
    assert_eq!(result["cursor"], 13);
}

#[test]
fn kill_to_start_and_yank() {
    let mut s = session();
    insert(&mut s, "abc def");
    act_dir(&mut s, "move_word", "back");
    let result = act(&mut s, "kill_to_start");
    assert_eq!(result["text"], "def");
    assert_eq!(result["cursor"], 0);
    let result = act(&mut s, "yank");
    assert_eq!(result["text"], "abc def");
}

#[test]
fn delete_char_goes_back_by_default_and_forward_on_request() {
    let mut s = session();
    insert(&mut s, "abc");
    assert_eq!(act(&mut s, "delete_char")["text"], "ab");
    act_dir(&mut s, "move_char", "back");
    let result = act_dir(&mut s, "delete_char", "forward");
    assert_eq!(result["text"], "a");
    assert_eq!(result["cursor"], 1);
}

#[test]
fn move_line_goes_to_either_end() {
    let mut s = session();
    insert(&mut s, "abc");
    assert_eq!(act_dir(&mut s, "move_line", "back")["cursor"], 0);
    assert_eq!(act_dir(&mut s, "move_line", "forward")["cursor"], 3);
}

#[test]
fn transpose_swaps_the_two_graphemes_around_the_cursor() {
    let mut s = session();
    insert(&mut s, "abcd");
    act_dir(&mut s, "move_char", "back");
    let result = act(&mut s, "transpose");
    assert_eq!(result["text"], "abdc");
    assert_eq!(result["cursor"], 4);
    act_dir(&mut s, "move_line", "back");
    act_dir(&mut s, "move_char", "forward");
    let result = act(&mut s, "transpose");
    assert_eq!(result["text"], "badc");
    assert_eq!(result["cursor"], 2);
}

#[test]
fn transpose_with_less_than_two_graphemes_changes_nothing() {
    let mut s = session();
    insert(&mut s, "a");
    assert_eq!(act(&mut s, "transpose")["text"], "a");
}

#[test]
fn combining_characters_are_one_grapheme() {
    let mut s = session();
    // "e" + combining acute, twice: two graphemes, four code points.
    assert_eq!(insert(&mut s, "e\u{301}e\u{301}")["cursor"], 2);
    let result = act_dir(&mut s, "move_char", "back");
    assert_eq!(result["cursor"], 1);
    let result = act(&mut s, "delete_char");
    assert_eq!(result["text"], "e\u{301}");
    assert_eq!(result["cursor"], 0);
}

#[test]
fn delete_word_back_and_move_word_do_not_split_a_combining_run() {
    let mut s = session();
    insert(&mut s, "ab cafe\u{301}\u{302}");
    let result = act(&mut s, "delete_word_back");
    assert_eq!(result["text"], "ab ");
    assert_eq!(result["cursor"], 3);
    insert(&mut s, "x\u{301}\u{302}\u{303}");
    let result = act_dir(&mut s, "move_word", "back");
    assert_eq!(result["cursor"], 3);
    let result = act_dir(&mut s, "move_word", "forward");
    assert_eq!(result["cursor"], 4);
}

#[test]
fn history_recall_replaces_the_line_and_insert_edits_the_recalled_line() {
    let mut s = session();
    state(&mut s).open(PromptKind::Command);
    state(&mut s).accept("first");
    state(&mut s).open(PromptKind::Command);
    state(&mut s).accept("second");
    state(&mut s).open(PromptKind::Command);
    insert(&mut s, "draft");
    let result = act_dir(&mut s, "history", "back");
    assert_eq!(result["text"], "second");
    assert_eq!(result["cursor"], 6);
    let result = act_dir(&mut s, "history", "back");
    assert_eq!(result["text"], "first");
    let result = act_dir(&mut s, "history", "forward");
    assert_eq!(result["text"], "second");
    let result = insert(&mut s, "!");
    assert_eq!(result["text"], "second!");
    let result = act_dir(&mut s, "history", "forward");
    assert_eq!(result["text"], "draft");
    assert_eq!(result["cursor"], 5);
}

#[test]
fn command_and_search_prompts_have_separate_histories() {
    let mut s = session();
    state(&mut s).open(PromptKind::Command);
    state(&mut s).accept("nav.back");
    state(&mut s).open(PromptKind::Search);
    state(&mut s).accept("needle");
    state(&mut s).open(PromptKind::Search);
    assert_eq!(act_dir(&mut s, "history", "back")["text"], "needle");
    assert_eq!(act_dir(&mut s, "history", "back")["text"], "needle");
    state(&mut s).open(PromptKind::Command);
    assert_eq!(act_dir(&mut s, "history", "back")["text"], "nav.back");
}

#[test]
fn control_characters_in_inserted_text_are_dropped() {
    let mut s = session();
    let result = insert(&mut s, "a\x1b[31m\nb\t");
    assert_eq!(result["text"], "a[31mb");
}

#[test]
fn bad_parameters_are_invalid_params() {
    let mut s = session();
    assert!(
        s.dispatch("prompt.edit", json!({ "action": "nope" }))
            .is_err()
    );
    assert!(
        s.dispatch("prompt.edit", json!({ "action": "insert" }))
            .is_err()
    );
    assert!(
        s.dispatch(
            "prompt.edit",
            json!({ "action": "move_char", "direction": "sideways" })
        )
        .is_err()
    );
}

mod property {
    use super::*;
    use proptest::prelude::*;
    use unicode_segmentation::UnicodeSegmentation;

    #[derive(Debug, Clone)]
    enum Step {
        Insert(String),
        DeleteChar(&'static str),
    }

    fn step() -> impl Strategy<Value = Step> {
        prop_oneof![
            "[a-z \u{301}\u{4e2d}\u{1F926}]{0,4}".prop_map(Step::Insert),
            prop_oneof![Just("back"), Just("forward")].prop_map(Step::DeleteChar),
        ]
    }

    proptest! {
        #[test]
        fn the_cursor_stays_within_the_text_in_graphemes(steps in prop::collection::vec(step(), 0..40)) {
            let mut s = session();
            for step in steps {
                let result = match step {
                    Step::Insert(text) if text.is_empty() => continue,
                    Step::Insert(text) => insert(&mut s, &text),
                    Step::DeleteChar(direction) => act_dir(&mut s, "delete_char", direction),
                };
                let text = result["text"].as_str().unwrap();
                let cursor = result["cursor"].as_u64().unwrap() as usize;
                prop_assert!(cursor <= text.graphemes(true).count());
                prop_assert_eq!(state(&mut s).cursor(), cursor);
            }
        }
    }
}

#[test]
fn the_command_string_a_typed_key_is_bound_to_inserts_that_character() {
    let mut s = session();
    for command in [
        r#"prompt.edit action=insert text="\"j\"""#,
        r#"prompt.edit action=insert text=" ""#,
        r#"prompt.edit action=insert text="\"7\"""#,
    ] {
        let (method, params) = codeless_core::command::parse_command_string(command).unwrap();
        s.dispatch(&method, params).unwrap();
    }
    assert_eq!(state(&mut s).text(), "j 7");
}
