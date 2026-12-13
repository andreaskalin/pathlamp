//! Handlers that dispatch other commands: `register_with_context`.

use pathlamp_command::{
    CommandSpec, Context, Error, Layer, MAX_DISPATCH_DEPTH, RegisterError, Registry, Stability,
    code,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Deserialize, JsonSchema)]
struct CallParams {
    method: String,
}

#[derive(Default)]
struct Outer(Vec<String>);

#[derive(Default)]
struct Inner(u32);

fn spec(name: &str) -> CommandSpec {
    CommandSpec::new(name, Layer::Session, Stability::Stable, "A test command.")
}

/// `inner.bump` counts in `Inner`; `outer.call` dispatches `method`
/// and records each result in `Outer`.
fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.insert_state(Outer::default()).unwrap();
    registry.insert_state(Inner::default()).unwrap();
    registry
        .register_with_state(spec("inner.bump"), |inner: &mut Inner, _: NoParams| {
            inner.0 += 1;
            Ok::<_, Error>(inner.0)
        })
        .unwrap();
    registry
        .register_with_context(
            spec("outer.call"),
            |ctx: &mut Context<'_, Outer>, p: CallParams| {
                let result = ctx.dispatch(&p.method, json!({}))?;
                ctx.state_mut().0.push(result.to_string());
                Ok::<_, Error>(result)
            },
        )
        .unwrap();
    registry
}

#[test]
fn a_handler_dispatches_another_command_and_gets_its_result() {
    let mut registry = registry();
    assert_eq!(
        registry.dispatch("outer.call", json!({"method": "inner.bump"})),
        Ok(json!(1))
    );
    assert_eq!(
        registry.dispatch("outer.call", json!({"method": "inner.bump"})),
        Ok(json!(2))
    );
}

#[test]
fn state_slots_stay_isolated_across_a_nested_dispatch() {
    let mut registry = registry();
    registry
        .dispatch("outer.call", json!({"method": "inner.bump"}))
        .unwrap();
    assert_eq!(registry.state::<Inner>().unwrap().0, 1);
    assert_eq!(registry.state::<Outer>().unwrap().0, ["1"]);
}

#[test]
fn a_nested_call_to_an_unknown_method_surfaces_its_error() {
    let mut registry = registry();
    let error = registry
        .dispatch("outer.call", json!({"method": "view.scroll"}))
        .unwrap_err();
    assert_eq!(error.code(), code::UNKNOWN_METHOD);
    assert!(registry.state::<Outer>().unwrap().0.is_empty());
}

#[test]
fn a_nested_call_is_validated_like_an_external_one() {
    let mut registry = Registry::new();
    registry.insert_state(Outer::default()).unwrap();
    registry
        .register(spec("test.echo"), |p: CallParams| Ok::<_, Error>(p.method))
        .unwrap();
    registry
        .register_with_context(
            spec("test.bad"),
            |ctx: &mut Context<'_, Outer>, _: NoParams| {
                ctx.dispatch("test.echo", json!({"method": "x", "zap": 1}))
            },
        )
        .unwrap();
    let error = registry.dispatch("test.bad", json!({})).unwrap_err();
    assert_eq!(error.kind(), "rpc.unknown_param");
}

#[test]
fn nesting_deeper_than_the_limit_is_error_1000() {
    let mut registry = Registry::new();
    registry.insert_state(Inner::default()).unwrap();
    registry
        .register_with_context(
            spec("test.recurse"),
            |ctx: &mut Context<'_, Inner>, _: NoParams| {
                ctx.state_mut().0 += 1;
                ctx.dispatch("test.recurse", json!({}))
            },
        )
        .unwrap();
    let error = registry.dispatch("test.recurse", json!({})).unwrap_err();
    assert_eq!(error.code(), code::INTERNAL);
    assert_eq!(error.kind(), "rpc.recursion_limit");
    let calls = registry.state::<Inner>().unwrap().0;
    assert_eq!(calls as usize, MAX_DISPATCH_DEPTH + 1);
}

#[test]
fn the_depth_is_restored_after_the_limit_is_hit() {
    let mut registry = registry();
    registry
        .register_with_context(
            spec("test.recurse"),
            |ctx: &mut Context<'_, Inner>, _: NoParams| ctx.dispatch("test.recurse", json!({})),
        )
        .unwrap();
    registry.dispatch("test.recurse", json!({})).unwrap_err();
    assert_eq!(
        registry.dispatch("outer.call", json!({"method": "inner.bump"})),
        Ok(json!(1))
    );
}

#[test]
fn a_context_command_needs_its_state_slot_first() {
    let mut registry = Registry::new();
    let error = registry
        .register_with_context(
            spec("outer.call"),
            |_: &mut Context<'_, Outer>, _: NoParams| Ok::<_, Error>(Value::Null),
        )
        .unwrap_err();
    assert!(matches!(error, RegisterError::MissingState { .. }));
}

#[test]
fn a_handler_reaches_another_state_slot_and_a_missing_one_is_none() {
    let mut registry = registry();
    registry
        .register_with_context(
            spec("outer.bump_inner"),
            |ctx: &mut Context<'_, Outer>, _: NoParams| {
                let inner = ctx.other_state::<Inner>().map(|i| {
                    i.0 += 10;
                    i.0
                });
                let missing = ctx.other_state::<String>().is_none();
                Ok::<_, Error>(json!({"inner": inner, "missing": missing}))
            },
        )
        .unwrap();
    assert_eq!(
        registry.dispatch("outer.bump_inner", json!({})),
        Ok(json!({"inner": 10, "missing": true}))
    );
    assert_eq!(registry.state::<Inner>().unwrap().0, 10);
}

/// A handler that changes the command set: `set.swap` unregisters
/// `inner.bump`, itself included in what it may replace, and registers
/// `inner.fresh`.
#[test]
fn a_context_handler_can_unregister_and_register_commands() {
    let mut registry = registry();
    registry
        .register_with_context(
            spec("set.swap"),
            |ctx: &mut Context<'_, Inner>, _: NoParams| {
                let registry = ctx.registry_mut();
                assert!(registry.unregister("inner.bump"));
                assert!(registry.unregister("set.swap"), "the running command too");
                registry
                    .register(spec("inner.fresh"), |_: NoParams| Ok::<_, Error>("fresh"))
                    .unwrap();
                Ok::<_, Error>(())
            },
        )
        .unwrap();
    assert_eq!(registry.dispatch("set.swap", json!({})), Ok(Value::Null));
    assert_eq!(
        registry
            .dispatch("inner.bump", json!({}))
            .unwrap_err()
            .code(),
        code::UNKNOWN_METHOD
    );
    assert_eq!(
        registry.dispatch("set.swap", json!({})).unwrap_err().code(),
        code::UNKNOWN_METHOD
    );
    assert_eq!(
        registry.dispatch("inner.fresh", json!({})),
        Ok(json!("fresh"))
    );
}
