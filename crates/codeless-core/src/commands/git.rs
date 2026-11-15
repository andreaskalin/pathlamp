//! `git.*`: commands on git's output, through `codeless-git`. None yet.

use codeless_command::{RegisterError, Registry};

pub(super) fn register(_registry: &mut Registry) -> Result<(), RegisterError> {
    Ok(())
}
