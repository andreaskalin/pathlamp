//! Command registry, dispatcher, parameter schemas, errors, and event bus.
//!
//! Every command goes through [`Registry::dispatch`]:
//!
//! ```
//! use pathlamp_command::{CommandSpec, Error, Layer, Registry, Stability};
//! use serde_json::json;
//!
//! #[derive(serde::Deserialize, schemars::JsonSchema)]
//! struct Params {
//!     count: i64,
//! }
//!
//! let mut registry = Registry::new();
//! registry
//!     .register(
//!         CommandSpec::new("demo.double", Layer::Primitive, Stability::Unstable, "Doubles `count`."),
//!         |p: Params| Ok::<_, Error>(p.count * 2),
//!     )
//!     .unwrap();
//! assert_eq!(registry.dispatch("demo.double", json!({"count": 21})), Ok(json!(42)));
//! assert_eq!(registry.dispatch("demo.double", json!({})).unwrap_err().code(), -32602);
//! ```

mod bus;
mod error;
mod registry;
mod string;
mod suggest;

pub use bus::{Bus, Event, FIRST_SEQ, MAX_QUEUED_EVENTS, SubscriptionId, matches};
pub use error::{Error, MAX_REQUEST_LINE, code};
pub use registry::{
    CommandInfo, CommandSpec, Context, Layer, MAX_DISPATCH_DEPTH, RegisterError, Registry,
    Stability,
};
pub use string::{
    CommandStringError, format_command_string, parse_command_args, parse_command_string,
};
pub use suggest::did_you_mean;

// Shared parameter and result types for commands that take or return
// nothing. Plain comments, not doc comments: a doc comment would become
// the schema description, and the generated command reference must not
// change.

// A command that takes no parameters.
#[derive(serde::Deserialize, schemars::JsonSchema)]
pub struct NoParams {}

// A command that returns an empty object.
#[derive(serde::Serialize, schemars::JsonSchema)]
pub struct Empty {}
