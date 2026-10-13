//! The option `clipboard` and its value type.

use codeless_command::code;
use codeless_config::Options;
use codeless_config::clipboard::Policy;
use proptest::prelude::*;
use serde_json::json;

#[test]
fn the_five_forms_parse() {
    assert_eq!("auto".parse(), Ok(Policy::Auto));
    assert_eq!("osc52".parse(), Ok(Policy::Osc52));
    assert_eq!("native".parse(), Ok(Policy::Native));
    assert_eq!("off".parse(), Ok(Policy::Off));
    assert_eq!(
        "command:xclip -selection clipboard".parse(),
        Ok(Policy::Command("xclip -selection clipboard".to_owned()))
    );
}

#[test]
fn both_ways_parses_and_displays_as_osc52_plus_native() {
    assert_eq!("osc52+native".parse(), Ok(Policy::Osc52Native));
    assert_eq!(Policy::Osc52Native.to_string(), "osc52+native");
    for near in ["osc52 + native", "native+osc52", "osc52+", "OSC52+native"] {
        assert!(near.parse::<Policy>().is_err(), "{near:?}");
    }
}

#[test]
fn anything_else_is_refused_with_a_message_naming_the_forms() {
    for bad in [
        "",
        "Auto",
        "osc 52",
        "command",
        "command:",
        "command:   ",
        "x",
    ] {
        let message = bad.parse::<Policy>().unwrap_err();
        assert!(message.contains("auto"), "{bad:?}: {message}");
        assert!(message.contains("command:"), "{bad:?}: {message}");
    }
}

#[test]
fn display_is_the_form_that_parses_back() {
    for policy in [
        Policy::Auto,
        Policy::Osc52,
        Policy::Native,
        Policy::Osc52Native,
        Policy::Off,
        Policy::Command("wl-copy".to_owned()),
    ] {
        assert_eq!(policy.to_string().parse(), Ok(policy));
    }
    assert_eq!(Policy::Command("a b".to_owned()).to_string(), "command:a b");
}

proptest! {
    #[test]
    fn a_command_policy_round_trips(program in "[a-z][a-z0-9./-]{0,12}( -?[a-z0-9]{1,6}){0,3}") {
        let policy = Policy::Command(program);
        prop_assert_eq!(policy.to_string().parse(), Ok(policy));
    }

    #[test]
    fn parsing_never_panics_and_what_parses_displays_back(text in "\\PC{0,20}") {
        if let Ok(policy) = text.parse::<Policy>() {
            prop_assert_eq!(policy.to_string(), text);
        }
    }
}

#[test]
fn the_option_exists_with_default_auto_a_description_and_a_schema() {
    let options = Options::builtin();
    assert_eq!(options.get("clipboard").unwrap(), &json!("auto"));
    let info = options
        .list()
        .into_iter()
        .find(|o| o.name == "clipboard")
        .unwrap();
    assert!(info.description.contains("osc52"), "{}", info.description);
    assert!(
        info.description.contains("osc52+native"),
        "{}",
        info.description
    );
    assert_eq!(info.schema["type"], "string");
}

#[test]
fn the_option_takes_valid_policies_and_rejects_the_rest() {
    let mut options = Options::builtin();
    for ok in [
        "osc52",
        "native",
        "osc52+native",
        "off",
        "auto",
        "command:wl-copy",
    ] {
        options.set("clipboard", json!(ok)).unwrap();
        assert_eq!(options.get("clipboard").unwrap(), &json!(ok));
    }
    for bad in [json!("bogus"), json!("command:"), json!(true), json!(3)] {
        let e = options.set("clipboard", bad).unwrap_err();
        assert_eq!(e.code(), code::INVALID_PARAMS);
    }
    assert_eq!(options.get("clipboard").unwrap(), &json!("command:wl-copy"));
}
