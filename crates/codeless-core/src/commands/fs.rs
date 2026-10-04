//! `fs.*`: queries on the filesystem. Pure: no session state.

use std::path::Path;

use codeless_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The environment variable that names the project root when the
/// document is in no git work tree.
const ROOT_VARIABLE: &str = "CODELESS_ROOT";

#[derive(Deserialize, JsonSchema)]
struct ResolveParams {
    /// A link target as written in the document, such as
    /// `architecture.md`, `file.md#usage`, `file.md#L10` or
    /// `file.rs:12:5`. Percent-escapes are decoded.
    target: String,
    /// The file the target was written in.
    from: String,
}

/// A line and column, 1-based.
#[derive(Serialize, JsonSchema)]
struct LinePos {
    line: usize,
    col: usize,
}

#[derive(Serialize, JsonSchema)]
struct ResolveResult {
    /// The target as resolved, not canonicalised.
    path: String,
    exists: bool,
    /// A heading slug, when the target had `#<slug>`. Whether such a
    /// heading exists is not checked.
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<String>,
    /// The line, when the target had `#L<n>`, `:<line>` or
    /// `:<line>:<col>`. Never set together with `anchor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pos: Option<LinePos>,
    /// The path is not inside the project root.
    outside_root: bool,
}

/// Resolves `target` written in `from` against the project root as
/// `fs.resolve` does: `CODELESS_ROOT`, else the working directory, is
/// the root when `from` is in no git work tree.
pub(super) fn resolve_target(target: &str, from: &Path) -> codeless_fs::Resolved {
    let root = std::env::var_os(ROOT_VARIABLE)
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_default();
    codeless_fs::resolve(target, from, &root)
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "fs.resolve",
            Layer::Primitive,
            Stability::Unstable,
            "Resolves a link `target` written in the file `from` to a path. \
             A relative target is tried against the directory of `from` \
             first, then against the project root: the nearest ancestor of \
             `from` containing `.git`, else `CODELESS_ROOT`, else the \
             directory codeless was started in. A `#L<n>`, `:<line>` or \
             `:<line>:<col>` suffix gives `pos`; another `#<slug>` suffix \
             gives `anchor`. `outside_root` is true when the path, with \
             symbolic links followed, is outside the project root; the \
             target is still resolved. A target that matches nothing is \
             not an error: `exists` is false.",
        ),
        |p: ResolveParams| {
            let resolved = resolve_target(&p.target, Path::new(&p.from));
            Ok::<ResolveResult, Error>(ResolveResult {
                path: resolved.path.to_string_lossy().into_owned(),
                exists: resolved.exists,
                anchor: resolved.anchor,
                pos: resolved.pos.map(|p| LinePos {
                    line: p.line,
                    col: p.col,
                }),
                outside_root: resolved.outside_root,
            })
        },
    )
}
