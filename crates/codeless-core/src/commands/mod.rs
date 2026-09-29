//! Every command, one module per namespace. [`NAMESPACES`] is the one
//! list of them.

use codeless_command::{RegisterError, Registry};

mod doc;
mod rpc;

type Register = fn(&mut Registry) -> Result<(), RegisterError>;

/// Each namespace's registration function.
const NAMESPACES: [Register; 2] = [rpc::register, doc::register];

/// Registers every command. A registration error is a bug in this
/// crate (a bad or duplicate name), so it panics.
pub(crate) fn register_all(registry: &mut Registry) {
    for register in NAMESPACES {
        register(registry).expect("command registration is valid");
    }
}
