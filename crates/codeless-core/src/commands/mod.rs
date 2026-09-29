//! Every command, one module per namespace. [`NAMESPACES`] is the one
//! list of them.

use codeless_command::{RegisterError, Registry};

use crate::discovery::{self, Discovery};

mod doc;
mod keys;
mod rpc;

type Register = fn(&mut Registry) -> Result<(), RegisterError>;

/// Each namespace's registration function.
const NAMESPACES: [Register; 3] = [rpc::register, doc::register, keys::register];

/// Registers every command, then fills the [`Discovery`] slot that
/// `rpc.discover` serves from the finished registry. This is the one
/// place that does it: the refresh comes after the whole list, so the
/// document includes every command, `rpc.discover` itself among them.
/// A registration error is a bug in this crate (a bad or duplicate
/// name), so it panics.
pub(crate) fn register_all(registry: &mut Registry) {
    registry
        .insert_state(Discovery::default())
        .expect("the discovery slot is inserted once");
    for register in NAMESPACES {
        register(registry).expect("command registration is valid");
    }
    let document = discovery::build(registry);
    *registry
        .state_mut::<Discovery>()
        .expect("the discovery slot was inserted above") = document;
}
