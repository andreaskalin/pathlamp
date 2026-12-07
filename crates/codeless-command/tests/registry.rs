//! The registry and its single entry point, `dispatch`, driven through
//! real registered commands.

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability, code};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize, JsonSchema)]
struct EchoParams {
    text: String,
}

#[derive(Serialize, JsonSchema)]
struct EchoResult {
    text: String,
    length: usize,
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

fn spec(name: &str) -> CommandSpec {
    CommandSpec::new(name, Layer::Primitive, Stability::Stable, "A test command.")
}

fn echo_registry() -> Registry {
    let mut registry = Registry::new();
    registry
        .register(spec("test.echo"), |p: EchoParams| {
            Ok(EchoResult {
                length: p.text.len(),
                text: p.text,
            })
        })
        .unwrap();
    registry
}

#[test]
fn unknown_method_is_minus_32601() {
    let mut registry = echo_registry();
    let error = registry.dispatch("nav.back", json!({})).unwrap_err();
    assert_eq!(error.code(), code::UNKNOWN_METHOD);
    assert_eq!(error.kind(), "rpc.unknown_method");
}

#[test]
fn missing_required_field_is_minus_32602_with_a_kind() {
    let mut registry = echo_registry();
    let error = registry.dispatch("test.echo", json!({})).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "rpc.invalid_params");
    assert!(error.message().contains("text"), "{}", error.message());
}

#[test]
fn wrongly_typed_field_is_minus_32602() {
    let mut registry = echo_registry();
    let error = registry
        .dispatch("test.echo", json!({"text": 3}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
}

#[test]
fn positional_params_are_rejected_as_minus_32602() {
    let mut registry = echo_registry();
    let error = registry.dispatch("test.echo", json!(["hi"])).unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "rpc.invalid_params");
}

#[test]
fn omitted_params_mean_an_empty_object() {
    let mut registry = Registry::new();
    registry
        .register(spec("test.ping"), |_: NoParams| Ok(json!("pong")))
        .unwrap();
    assert_eq!(
        registry.dispatch("test.ping", Value::Null),
        Ok(json!("pong"))
    );
    assert_eq!(registry.dispatch("test.ping", json!({})), Ok(json!("pong")));
}

#[test]
fn valid_params_return_the_handler_result_unchanged() {
    let mut registry = echo_registry();
    let result = registry.dispatch("test.echo", json!({"text": "héllo"}));
    assert_eq!(result, Ok(json!({"text": "héllo", "length": 6})));
}

#[derive(Default)]
struct Calls(u32);

#[test]
fn valid_params_call_the_handler_exactly_once() {
    let mut registry = Registry::new();
    registry.insert_state(Calls::default()).unwrap();
    registry
        .register_with_state(spec("test.count"), |calls: &mut Calls, _: NoParams| {
            calls.0 += 1;
            Ok(calls.0)
        })
        .unwrap();
    assert_eq!(registry.dispatch("test.count", json!({})), Ok(json!(1)));
    assert_eq!(registry.state::<Calls>().unwrap().0, 1);
}

#[test]
fn invalid_params_do_not_call_the_handler() {
    let mut registry = Registry::new();
    registry.insert_state(Calls::default()).unwrap();
    registry
        .register_with_state(spec("test.count"), |calls: &mut Calls, _: EchoParams| {
            calls.0 += 1;
            Ok(())
        })
        .unwrap();
    assert!(registry.dispatch("test.count", json!({})).is_err());
    assert_eq!(registry.state::<Calls>().unwrap().0, 0);
}

#[derive(Deserialize, JsonSchema)]
struct FailParams {
    code: i32,
}

#[test]
fn handler_application_errors_keep_their_code_and_kind() {
    let mut registry = Registry::new();
    registry
        .register(spec("test.fail"), |p: FailParams| -> Result<(), Error> {
            Err(match p.code {
                1000 => Error::internal("test.internal", "bug"),
                1001 => Error::not_found("test.not_found", "gone"),
                1002 => Error::nothing_to_do("test.nothing_to_do", "idle"),
                1003 => Error::not_permitted("test.not_permitted", "no"),
                1004 => Error::unavailable("test.unavailable", "missing"),
                1005 => Error::cancelled("test.cancelled", "stopped"),
                _ => Error::no_client("test.no_client", "alone"),
            })
        })
        .unwrap();
    let expected = [
        (1000, "test.internal"),
        (1001, "test.not_found"),
        (1002, "test.nothing_to_do"),
        (1003, "test.not_permitted"),
        (1004, "test.unavailable"),
        (1005, "test.cancelled"),
        (1006, "test.no_client"),
    ];
    for (code, kind) in expected {
        let error = registry
            .dispatch("test.fail", json!({"code": code}))
            .unwrap_err();
        assert_eq!((error.code(), error.kind()), (code, kind));
    }
}

#[test]
fn handler_error_extra_data_passes_through() {
    let mut registry = Registry::new();
    registry
        .register(spec("search.compile"), |_: NoParams| -> Result<(), Error> {
            Err(Error::invalid_params("search.invalid_pattern", "unclosed")
                .with_data("offset", json!(4)))
        })
        .unwrap();
    let error = registry.dispatch("search.compile", json!({})).unwrap_err();
    assert_eq!(error.kind(), "search.invalid_pattern");
    assert_eq!(error.data("offset"), Some(&json!(4)));
}

// Two domains, two private state types. Each handler receives only
// `&mut` of its own domain's state; nothing else is reachable from it.
#[derive(Default)]
struct Alpha {
    seen: Vec<String>,
}

#[derive(Default)]
struct Beta {
    total: i64,
}

#[derive(Deserialize, JsonSchema)]
struct Word {
    word: String,
}

#[derive(Deserialize, JsonSchema)]
struct Amount {
    amount: i64,
}

fn two_domain_registry() -> Registry {
    let mut registry = Registry::new();
    registry.insert_state(Alpha::default()).unwrap();
    registry.insert_state(Beta::default()).unwrap();
    registry
        .register_with_state(spec("alpha.add"), |a: &mut Alpha, p: Word| {
            a.seen.push(p.word);
            Ok(a.seen.len())
        })
        .unwrap();
    registry
        .register_with_state(spec("alpha.list"), |a: &mut Alpha, _: NoParams| {
            Ok(a.seen.clone())
        })
        .unwrap();
    registry
        .register_with_state(spec("beta.add"), |b: &mut Beta, p: Amount| {
            b.total += p.amount;
            Ok(b.total)
        })
        .unwrap();
    registry
}

#[test]
fn distinct_state_slots_are_isolated_from_each_other() {
    let mut registry = two_domain_registry();
    assert_eq!(
        registry.dispatch("alpha.add", json!({"word": "x"})),
        Ok(json!(1))
    );
    assert_eq!(
        registry.dispatch("beta.add", json!({"amount": 5})),
        Ok(json!(5))
    );
    assert_eq!(
        registry.dispatch("alpha.add", json!({"word": "y"})),
        Ok(json!(2))
    );
    assert_eq!(
        registry.dispatch("beta.add", json!({"amount": -2})),
        Ok(json!(3))
    );

    assert_eq!(
        registry.dispatch("alpha.list", json!({})),
        Ok(json!(["x", "y"]))
    );
    assert_eq!(registry.state::<Alpha>().unwrap().seen, ["x", "y"]);
    assert_eq!(registry.state::<Beta>().unwrap().total, 3);
}

#[test]
fn state_can_be_prepared_between_dispatches() {
    let mut registry = two_domain_registry();
    registry.state_mut::<Beta>().unwrap().total = 40;
    assert_eq!(
        registry.dispatch("beta.add", json!({"amount": 2})),
        Ok(json!(42))
    );
}

#[test]
fn a_stateful_command_needs_its_slot_first() {
    let mut registry = Registry::new();
    let error = registry
        .register_with_state(spec("beta.add"), |b: &mut Beta, p: Amount| {
            b.total += p.amount;
            Ok(b.total)
        })
        .unwrap_err();
    assert!(
        matches!(error, RegisterError::MissingState { .. }),
        "{error}"
    );
}

#[test]
fn a_state_slot_is_inserted_once() {
    let mut registry = Registry::new();
    registry.insert_state(Beta::default()).unwrap();
    let error = registry.insert_state(Beta { total: 9 }).unwrap_err();
    assert!(matches!(error, RegisterError::DuplicateState(_)), "{error}");
    assert_eq!(registry.state::<Beta>().unwrap().total, 0);
}

#[test]
fn registering_a_name_twice_is_rejected_and_keeps_the_first() {
    let mut registry = echo_registry();
    let error = registry
        .register(spec("test.echo"), |_: NoParams| Ok("second"))
        .unwrap_err();
    assert_eq!(error, RegisterError::DuplicateName("test.echo".into()));
    assert_eq!(
        registry.dispatch("test.echo", json!({"text": "a"})),
        Ok(json!({"text": "a", "length": 1}))
    );
}

#[test]
fn method_names_must_follow_the_naming_rules() {
    for bad in [
        "",
        "echo",
        "Test.echo",
        "test.Echo",
        "test.echo.more",
        ".echo",
        "test.",
        "test.1st",
        "test-x.echo",
        "test.echo ",
    ] {
        let mut registry = Registry::new();
        let error = registry
            .register(spec(bad), |_: NoParams| Ok(()))
            .unwrap_err();
        assert_eq!(error, RegisterError::InvalidName(bad.into()), "{bad:?}");
    }
    for good in [
        "nav.back",
        "doc.outline",
        "dir.toggle_hidden",
        "user.send_to_claude",
        "code2.x9",
    ] {
        let mut registry = Registry::new();
        assert_eq!(
            registry.register(spec(good), |_: NoParams| Ok(())),
            Ok(()),
            "{good:?}"
        );
    }
}

#[test]
fn commands_are_introspectable_in_name_order() {
    let mut registry = echo_registry();
    registry
        .register(
            CommandSpec::new(
                "test.alpha",
                Layer::View,
                Stability::Internal,
                "First by name.",
            ),
            |_: NoParams| Ok(()),
        )
        .unwrap();
    let names: Vec<&str> = registry.commands().map(|c| c.name()).collect();
    assert_eq!(names, ["test.alpha", "test.echo"]);

    let alpha = registry.commands().next().unwrap();
    assert_eq!(alpha.layer(), Layer::View);
    assert_eq!(alpha.stability(), Stability::Internal);
    assert_eq!(alpha.description(), "First by name.");
}

#[test]
fn schemas_come_from_the_registered_types() {
    let registry = echo_registry();
    let echo = registry
        .commands()
        .find(|c| c.name() == "test.echo")
        .unwrap();
    assert_eq!(echo.params_schema()["required"], json!(["text"]));
    assert_eq!(
        echo.params_schema()["properties"]["text"]["type"],
        json!("string")
    );
    let mut result_required = echo.result_schema()["required"].as_array().unwrap().clone();
    result_required.sort_by_key(|v| v.as_str().unwrap().to_owned());
    assert_eq!(result_required, [json!("length"), json!("text")]);
}

#[test]
fn layer_and_stability_serialise_as_the_contract_names() {
    assert_eq!(
        serde_json::to_value([Layer::Primitive, Layer::Session, Layer::View]).unwrap(),
        json!(["primitive", "session", "view"])
    );
    assert_eq!(
        serde_json::to_value([Stability::Stable, Stability::Unstable, Stability::Internal])
            .unwrap(),
        json!(["stable", "unstable", "internal"])
    );
}

#[test]
fn a_registry_can_move_to_the_thread_that_owns_the_main_loop() {
    fn assert_send<T: Send>() {}
    assert_send::<Registry>();
}

#[test]
fn unknown_parameters_are_minus_32602_naming_the_keys() {
    let mut registry = echo_registry();
    let error = registry
        .dispatch("test.echo", json!({"text": "a", "cuont": 3, "zap": 1}))
        .unwrap_err();
    assert_eq!(error.code(), code::INVALID_PARAMS);
    assert_eq!(error.kind(), "rpc.unknown_param");
    assert!(error.message().contains("cuont"), "{}", error.message());
    assert!(error.message().contains("zap"), "{}", error.message());
    assert_eq!(error.data("keys"), Some(&json!(["cuont", "zap"])));
}

#[test]
fn unknown_parameters_do_not_call_the_handler() {
    let mut registry = Registry::new();
    registry.insert_state(Calls::default()).unwrap();
    registry
        .register_with_state(spec("test.count"), |calls: &mut Calls, _: NoParams| {
            calls.0 += 1;
            Ok(())
        })
        .unwrap();
    let error = registry
        .dispatch("test.count", json!({"count": 2}))
        .unwrap_err();
    assert_eq!(error.kind(), "rpc.unknown_param");
    assert_eq!(registry.state::<Calls>().unwrap().0, 0);
}

#[derive(Deserialize, JsonSchema)]
struct OptionalParams {
    #[serde(default)]
    limit: Option<u32>,
}

#[test]
fn optional_parameters_are_known() {
    let mut registry = Registry::new();
    registry
        .register(spec("test.opt"), |p: OptionalParams| Ok(p.limit))
        .unwrap();
    assert_eq!(
        registry.dispatch("test.opt", json!({"limit": 3})),
        Ok(json!(3))
    );
    assert_eq!(registry.dispatch("test.opt", json!({})), Ok(json!(null)));
}

#[test]
fn the_name_rule_is_public_and_is_the_one_registration_checks() {
    for name in ["user.word_count", "a.b", "nav.goto2"] {
        assert!(Registry::is_valid_name(name), "{name}");
    }
    for name in [
        "user.Word",
        "user.a.b",
        "user.1x",
        "user",
        "User.x",
        "user.",
        ".x",
    ] {
        assert!(!Registry::is_valid_name(name), "{name}");
        let refused = Registry::new().register(spec(name), |_: NoParams| Ok::<_, Error>(()));
        assert_eq!(refused, Err(RegisterError::InvalidName(name.to_owned())));
    }
}

#[test]
fn an_unregistered_command_is_unknown_and_its_name_is_free_again() {
    let mut registry = echo_registry();
    assert!(registry.unregister("test.echo"));
    assert!(registry.command("test.echo").is_none());
    let error = registry
        .dispatch("test.echo", json!({"text": "x"}))
        .unwrap_err();
    assert_eq!(error.code(), code::UNKNOWN_METHOD);
    assert!(!registry.unregister("test.echo"), "already gone");
    registry
        .register(spec("test.echo"), |_: NoParams| Ok::<_, Error>(7))
        .unwrap();
    assert_eq!(registry.dispatch("test.echo", json!({})), Ok(json!(7)));
}

#[test]
fn a_replaced_params_schema_is_the_one_described_and_decides_the_known_names() {
    let mut registry = echo_registry();
    let schema = json!({
        "type": "object",
        "properties": {"text": {"type": "string", "enum": ["a", "b"]}, "extra": {}}
    });
    assert!(registry.set_params_schema("test.echo", schema.clone()));
    assert_eq!(
        registry.command("test.echo").unwrap().params_schema(),
        &schema
    );
    // `extra` is now a known name, not an unknown parameter.
    assert!(
        registry
            .dispatch("test.echo", json!({"text": "a", "extra": 1}))
            .is_ok()
    );
}

#[test]
fn replacing_the_schema_of_no_command_is_false() {
    let mut registry = echo_registry();
    assert!(!registry.set_params_schema("test.nothing", json!({})));
}
