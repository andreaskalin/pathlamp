//! The dependency graph of `cargo metadata`, for the checks that walk it
//! (`no_c`, `rust_version`).

use std::collections::{BTreeMap, VecDeque};

use serde_json::Value;

/// Walks the resolved graph of `metadata` breadth first from `roots`
/// (package ids), along the dependencies that `follow` accepts. Gives
/// every package reached, with the one it was first reached from (none
/// for a root), so that the path back is a shortest one.
pub fn walk<'a>(
    metadata: &'a Value,
    roots: &[&'a str],
    follow: impl Fn(&Value) -> bool,
) -> Result<BTreeMap<&'a str, Option<&'a str>>, String> {
    let nodes = metadata
        .get("resolve")
        .and_then(|resolve| resolve.get("nodes"))
        .and_then(Value::as_array)
        .ok_or("metadata has no resolve.nodes")?;
    let mut deps: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for node in nodes {
        let Some(id) = node.get("id").and_then(Value::as_str) else {
            continue;
        };
        let edges = node
            .get("deps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|dep| follow(dep))
            .filter_map(|dep| dep.get("pkg").and_then(Value::as_str));
        deps.entry(id).or_default().extend(edges);
    }
    let mut parent: BTreeMap<&str, Option<&str>> = BTreeMap::new();
    let mut queue = VecDeque::new();
    for &root in roots {
        parent.insert(root, None);
        queue.push_back(root);
    }
    while let Some(id) = queue.pop_front() {
        for &next in deps.get(id).into_iter().flatten() {
            if !parent.contains_key(next) {
                parent.insert(next, Some(id));
                queue.push_back(next);
            }
        }
    }
    Ok(parent)
}

/// The names on the way from a root to the package `id`, in the result
/// of [`walk`], joined by arrows.
pub fn path_to(
    reached: &BTreeMap<&str, Option<&str>>,
    names: &BTreeMap<&str, &str>,
    id: &str,
) -> String {
    let mut path = vec![name_of(names, id)];
    let mut at = id;
    while let Some(&Some(up)) = reached.get(at) {
        path.push(name_of(names, up));
        at = up;
    }
    path.reverse();
    path.join(" -> ")
}

/// The name of each package of `metadata`, by id.
pub fn names(metadata: &Value) -> Result<BTreeMap<&str, &str>, String> {
    Ok(array(metadata, "packages")?
        .iter()
        .filter_map(|package| {
            Some((
                package.get("id").and_then(Value::as_str)?,
                package.get("name").and_then(Value::as_str)?,
            ))
        })
        .collect())
}

/// The name of the package `id`, or the id where it has none.
pub fn name_of<'a>(names: &BTreeMap<&'a str, &'a str>, id: &'a str) -> &'a str {
    names.get(id).copied().unwrap_or(id)
}

/// The list `key` at the top of `metadata`.
pub fn array<'a>(metadata: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    metadata
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("metadata has no {key}"))
}
