//! A directory as a document: one `line` block per entry, each carrying a
//! link to the entry, over synthetic text with one entry name per line.
//! Pure: the entries come from `pathlamp-fs`'s listing, already read.

use std::collections::HashMap;
use std::path::Path;

use pathlamp_fs::{Entry, Kind, SortKey};
use pathlamp_model::{
    Block, DirEntry, Document, DocumentKind, EntryRole, INITIAL_REVISION, Link, LinkKind, Span,
    SpanKind,
};
use pathlamp_text::{Pos, Range, TextStore, sanitise_line};

/// An entry of a directory tree: its children are the listing of the
/// directory when it is expanded, else empty.
#[derive(Debug, Clone)]
pub struct TreeNode {
    pub entry: Entry,
    pub children: Vec<TreeNode>,
    /// The entry is an open folder (its children may be none).
    pub expanded: bool,
}

impl TreeNode {
    pub fn new(entry: Entry) -> Self {
        TreeNode {
            entry,
            children: Vec::new(),
            expanded: false,
        }
    }
}

/// The visible rows of `nodes` in line order: each entry with its depth.
pub fn rows(nodes: &[TreeNode]) -> Vec<(usize, &Entry)> {
    let mut out = Vec::new();
    node_rows(nodes, 0, &mut out);
    out.into_iter().map(|(d, n)| (d, &n.entry)).collect()
}

/// The tree `nodes` narrowed to the entries whose name matches `text`
/// (see [`crate::matches`]). An entry stays when it matches or when an
/// entry below it does, so a match inside an expanded directory keeps
/// its parents for context; a kept entry's children are the kept ones.
pub fn filter_tree(nodes: &[TreeNode], text: &str) -> Vec<TreeNode> {
    filter_tree_with(nodes, &|name| crate::matches(name, text))
}

/// The tree `nodes` narrowed as [`filter_tree`] does, with the test of an
/// entry name given by `keep` instead of [`crate::matches`].
pub fn filter_tree_with(nodes: &[TreeNode], keep: &dyn Fn(&str) -> bool) -> Vec<TreeNode> {
    nodes
        .iter()
        .filter_map(|node| {
            let children = filter_tree_with(&node.children, keep);
            (keep(&node.entry.name) || !children.is_empty()).then(|| TreeNode {
                entry: node.entry.clone(),
                children,
                expanded: node.expanded,
            })
        })
        .collect()
}

/// The node of the entry at `path` anywhere in `nodes`.
pub fn find_node_mut<'a>(nodes: &'a mut [TreeNode], path: &Path) -> Option<&'a mut TreeNode> {
    for node in nodes {
        if node.entry.path == path {
            return Some(node);
        }
        if let Some(found) = find_node_mut(&mut node.children, path) {
            return Some(found);
        }
    }
    None
}

/// The directory document of `path` for `entries`, in the order given:
/// the tree of [`tree_document`] with nothing expanded.
pub fn directory_document(path: &str, entries: &[Entry]) -> Document {
    let nodes: Vec<TreeNode> = entries.iter().cloned().map(TreeNode::new).collect();
    tree_document(path, &nodes)
}

/// The text of an entry's line in three parts: the indent, the name
/// (with a directory's `/`) and the error, each possibly empty.
fn display_parts(entry: &Entry, depth: usize) -> [String; 3] {
    let mut name = sanitise_line(&entry.name);
    if entry.is_dir_like {
        name.push('/');
    }
    let error = entry.error.as_ref().map_or_else(String::new, |error| {
        format!(" [error: {}]", sanitise_line(&error.message))
    });
    ["  ".repeat(depth), name, error]
}

/// What the entry of `node`, `depth` levels down, is.
fn dir_entry(node: &TreeNode, depth: usize) -> DirEntry {
    let entry = &node.entry;
    let role = if entry.is_dir_like {
        EntryRole::Directory
    } else if entry.kind == Kind::Symlink {
        EntryRole::Symlink
    } else {
        EntryRole::File
    };
    DirEntry {
        role,
        depth,
        expanded: node.expanded,
        hidden: entry.name.starts_with('.'),
        error: entry
            .error
            .as_ref()
            .map(|error| sanitise_line(&error.message)),
    }
}

fn nest(
    rest: &mut std::iter::Peekable<std::vec::IntoIter<(usize, Block)>>,
    depth: usize,
) -> Vec<Block> {
    let mut out = Vec::new();
    while rest.peek().is_some_and(|(d, _)| *d >= depth) {
        let (_, mut block) = rest.next().expect("peeked");
        block.children = nest(rest, depth + 1);
        out.push(block);
    }
    out
}

/// The directory document of `path` for the tree `nodes`. The text is
/// the visible entries' names in line order, one per line and without a
/// final newline, a directory's with a trailing `/`, each indented two
/// spaces per level of depth, an entry that failed followed by its
/// error; control characters in a name (a newline included) are
/// replaced, so a name stays on its line. Each entry has a `line` block
/// carrying its [`DirEntry`]; an expanded entry's children are nested in
/// its block's `children`. A block's spans are the indent (plain), a
/// `link` span over the name, an explicit link to the entry's path, and
/// the error (plain); an empty part has no span.
pub fn tree_document(path: &str, nodes: &[TreeNode]) -> Document {
    let mut visible = Vec::new();
    node_rows(nodes, 0, &mut visible);
    let parts: Vec<[String; 3]> = visible
        .iter()
        .map(|(d, n)| display_parts(&n.entry, *d))
        .collect();
    let lines: Vec<String> = parts.iter().map(|p| p.concat()).collect();
    let text = TextStore::from_bytes(lines.join("\n").as_bytes());
    let mut flat = Document::from_text(path, text.clone()).blocks;
    flat.truncate(visible.len());
    let mut with_depth = Vec::new();
    for (((depth, node), parts), mut block) in visible.into_iter().zip(parts).zip(flat) {
        let link = Link::new(node.entry.path.to_string_lossy(), LinkKind::Explicit);
        let mut start = block.source.start.offset;
        for (i, part) in parts.into_iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            let end = start + part.len();
            let range = Range {
                start: text.offset_to_pos(start).expect("in the text"),
                end: text.offset_to_pos(end).expect("in the text"),
            };
            let span = if i == 1 {
                Span::new(SpanKind::Link, range, part).with_link(link.clone())
            } else {
                Span::new(SpanKind::Text, range, part)
            };
            block.spans.push(span);
            start = end;
        }
        block.entry = Some(dir_entry(node, depth));
        with_depth.push((depth, block));
    }
    let blocks = nest(&mut with_depth.into_iter().peekable(), 0);
    Document::new(
        path,
        DocumentKind::Directory,
        path,
        INITIAL_REVISION,
        text,
        blocks,
    )
}

/// The visible nodes of `nodes` in line order, each with its depth.
fn node_rows<'a>(nodes: &'a [TreeNode], depth: usize, out: &mut Vec<(usize, &'a TreeNode)>) {
    for node in nodes {
        out.push((depth, node));
        node_rows(&node.children, depth + 1, out);
    }
}

/// Sorts `entries` by `key` as a listing does (directories first), then,
/// with `reverse`, reverses the whole order.
pub fn sort_entries(entries: &mut [Entry], key: SortKey, reverse: bool) {
    pathlamp_fs::sort(entries, key);
    if reverse {
        entries.reverse();
    }
}

/// Where the cursor goes when a directory document's entries are replaced
/// by `new`: on the entry that `old` had at `line` (1-based) when it is
/// still there, else on the nearest line. `new` has at least one entry or
/// the result is line 1.
pub fn cursor_after_relist(old: &Document, new: &Document, line: usize) -> usize {
    let name_at = |document: &Document, line: usize| {
        document
            .text
            .line_text(line)
            .map(str::to_owned)
            .filter(|_| line <= document.text.line_count())
    };
    let count = new.text.line_count().max(1);
    let Some(name) = name_at(old, line) else {
        return line.clamp(1, count);
    };
    (1..=new.text.line_count())
        .find(|&l| name_at(new, l).as_deref() == Some(name.as_str()))
        .unwrap_or_else(|| line.clamp(1, count))
}

/// Which entry the cursor was on in each directory the reader entered a
/// subdirectory from, by directory path and entry name (not index: a
/// fresh listing may order or filter differently).
#[derive(Debug, Default)]
pub struct CursorMemory {
    entries: HashMap<String, String>,
}

impl CursorMemory {
    /// Records that the reader left `directory` through its entry `name`.
    pub fn remember(&mut self, directory: &str, name: &str) {
        self.entries.insert(directory.to_owned(), name.to_owned());
    }

    /// The entry recorded for `directory`, if any.
    pub fn recall(&self, directory: &str) -> Option<&str> {
        self.entries.get(directory).map(String::as_str)
    }
}

/// The 1-based line of the top-level entry called `name` in `nodes`.
pub fn entry_line(nodes: &[TreeNode], name: &str) -> Option<usize> {
    let mut line = 1;
    for node in nodes {
        if node.entry.name == name {
            return Some(line);
        }
        line += rows(std::slice::from_ref(node)).len();
    }
    None
}

/// The parent directory of `path`; `None` at the filesystem root.
pub fn parent_directory(path: &str) -> Option<String> {
    Path::new(path)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_string_lossy().into_owned())
}

/// The position of the start of `line` in `document`, or of the nearest
/// line it has: the last for a `line` past its end.
pub fn line_start(document: &Document, line: usize) -> Pos {
    let line = line.min(document.text.line_count());
    document
        .text
        .resolve(&pathlamp_text::PosSpec::at_line_col(line, 1))
        .unwrap_or(Pos {
            offset: 0,
            line: 1,
            col: 1,
        })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn entry(name: &str, dir: bool, size: Option<u64>) -> Entry {
        Entry {
            name: name.into(),
            path: PathBuf::from("/d").join(name),
            kind: if dir { Kind::Dir } else { Kind::File },
            size,
            mtime: None,
            error: None,
            is_dir_like: dir,
        }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry("sub", true, None),
            entry("a.md", false, Some(30)),
            entry("b.rs", false, Some(10)),
        ]
    }

    #[test]
    fn filter_tree_keeps_matches_and_the_parents_of_nested_matches() {
        let mut sub = TreeNode::new(entry("sub", true, None));
        sub.children = vec![
            TreeNode::new(entry("x.rs", false, None)),
            TreeNode::new(entry("y.md", false, None)),
        ];
        let nodes = vec![
            sub,
            TreeNode::new(entry("a.md", false, None)),
            TreeNode::new(entry("b.rs", false, None)),
        ];
        let kept = filter_tree(&nodes, ".MD");
        let names: Vec<_> = rows(&kept).iter().map(|r| r.1.name.clone()).collect();
        assert_eq!(names, ["sub", "y.md", "a.md"]);
        assert_eq!(rows(&filter_tree(&nodes, "")).len(), 5);
    }

    #[test]
    fn filter_tree_with_keeps_what_the_predicate_accepts_and_the_parents() {
        let mut sub = TreeNode::new(entry("sub", true, None));
        sub.children = vec![
            TreeNode::new(entry("x.rs", false, None)),
            TreeNode::new(entry("y.md", false, None)),
        ];
        let nodes = vec![
            sub,
            TreeNode::new(entry("a.md", false, None)),
            TreeNode::new(entry("b.rs", false, None)),
        ];
        let kept = filter_tree_with(&nodes, &|name| name.starts_with('x') || name == "b.rs");
        let names: Vec<_> = rows(&kept).iter().map(|r| r.1.name.clone()).collect();
        assert_eq!(names, ["sub", "x.rs", "b.rs"]);
        assert_eq!(rows(&filter_tree_with(&nodes, &|_| false)).len(), 0);
        assert_eq!(rows(&filter_tree_with(&nodes, &|_| true)).len(), 5);
    }

    #[test]
    fn one_line_block_per_entry_with_directories_marked() {
        let document = directory_document("/d", &sample());
        assert_eq!(document.kind, DocumentKind::Directory);
        assert_eq!(document.text.text(), "sub/\na.md\nb.rs");
        assert_eq!(document.blocks.len(), 3);
        assert!(
            document
                .blocks
                .iter()
                .all(|b| matches!(b.kind, pathlamp_model::BlockKind::Line))
        );
    }

    #[test]
    fn each_block_links_to_its_entry() {
        let document = directory_document("/d", &sample());
        let targets: Vec<&str> = document.links().map(|l| l.target.as_str()).collect();
        assert_eq!(targets, ["/d/sub", "/d/a.md", "/d/b.rs"]);
        assert!(document.links().all(|l| l.kind == LinkKind::Explicit));
        let block = &document.blocks[1];
        assert_eq!(block.spans[0].source, block.source);
        assert_eq!(block.spans[0].kind, SpanKind::Link);
    }

    #[test]
    fn an_empty_directory_has_no_blocks() {
        let document = directory_document("/d", &[]);
        assert!(document.blocks.is_empty());
        assert_eq!(document.text.text(), "");
    }

    #[test]
    fn a_newline_in_a_name_does_not_split_the_line() {
        let document = directory_document("/d", &[entry("a\nb", false, Some(1))]);
        assert_eq!(document.blocks.len(), 1);
        assert_eq!(document.text.line_count(), 1);
    }

    #[test]
    fn sorting_by_size_and_reversing() {
        let mut entries = sample();
        sort_entries(&mut entries, SortKey::Size, false);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["sub", "b.rs", "a.md"]);
        sort_entries(&mut entries, SortKey::Size, true);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["a.md", "b.rs", "sub"]);
    }

    #[test]
    fn the_cursor_follows_its_entry_or_the_nearest_line() {
        let old = directory_document("/d", &sample());
        let reordered = directory_document(
            "/d",
            &[entry("b.rs", false, None), entry("a.md", false, None)],
        );
        assert_eq!(cursor_after_relist(&old, &reordered, 2), 2);
        assert_eq!(cursor_after_relist(&old, &reordered, 3), 1);
        assert_eq!(cursor_after_relist(&old, &reordered, 1), 1);
        let one = directory_document("/d", &[entry("x", false, None)]);
        assert_eq!(cursor_after_relist(&old, &one, 3), 1);
        let none = directory_document("/d", &[]);
        assert_eq!(cursor_after_relist(&old, &none, 2), 1);
    }

    #[test]
    fn the_start_of_a_line_past_the_end_is_that_of_the_last_line() {
        let text =
            |bytes: &[u8]| Document::from_text("/f", pathlamp_text::TextStore::from_bytes(bytes));
        let place = |document: &Document, line| {
            let pos = line_start(document, line);
            (pos.line, pos.col, pos.offset)
        };
        for document in [text(b"one\ntwo"), text(b"one\ntwo\n")] {
            assert_eq!(place(&document, 0), (1, 1, 0));
            assert_eq!(place(&document, 1), (1, 1, 0));
            assert_eq!(place(&document, 2), (2, 1, 4));
            assert_eq!(place(&document, 3), (2, 1, 4));
            assert_eq!(place(&document, 55), (2, 1, 4));
        }
        assert_eq!(place(&text(b""), 7), (1, 1, 0));
    }

    #[test]
    fn memory_is_by_directory_and_entry_name() {
        let mut memory = CursorMemory::default();
        assert_eq!(memory.recall("/d"), None);
        memory.remember("/d", "sub");
        memory.remember("/d", "other");
        memory.remember("/e", "x");
        assert_eq!(memory.recall("/d"), Some("other"));
        assert_eq!(memory.recall("/e"), Some("x"));
    }

    #[test]
    fn an_entry_is_found_by_name_whatever_its_place() {
        let nodes: Vec<TreeNode> = sample().into_iter().map(TreeNode::new).collect();
        assert_eq!(entry_line(&nodes, "a.md"), Some(2));
        assert_eq!(entry_line(&nodes, "nope"), None);
    }

    fn tree() -> Vec<TreeNode> {
        let mut nodes: Vec<TreeNode> = sample().into_iter().map(TreeNode::new).collect();
        nodes[0].children = vec![
            TreeNode::new(entry("inner", true, None)),
            TreeNode::new(entry("c.txt", false, Some(1))),
        ];
        nodes[0].children[0].children = vec![TreeNode::new(entry("deep", false, Some(1)))];
        nodes
    }

    #[test]
    fn children_are_nested_blocks_over_indented_text() {
        let document = tree_document("/d", &tree());
        assert_eq!(
            document.text.text(),
            "sub/\n  inner/\n    deep\n  c.txt\na.md\nb.rs"
        );
        assert_eq!(document.blocks.len(), 3);
        let sub = &document.blocks[0];
        assert_eq!(sub.children.len(), 2);
        assert_eq!(sub.children[0].children.len(), 1);
        assert_eq!(sub.children[1].children.len(), 0);
        assert_eq!(document.links().count(), 6);
    }

    #[test]
    fn an_entry_after_an_expansion_is_found_below_the_children() {
        assert_eq!(entry_line(&tree(), "b.rs"), Some(6));
    }

    #[test]
    fn a_failed_entry_shows_its_error() {
        let mut failed = entry("gone", true, None);
        failed.error = Some(pathlamp_fs::EntryError {
            code: 1001,
            message: "no such directory".into(),
        });
        let document = directory_document("/d", &[failed]);
        assert_eq!(document.text.text(), "gone/ [error: no such directory]");
    }

    /// The kind and text of each span of `block`, and whether it links.
    fn span_layout(document: &Document, block: &Block) -> Vec<(SpanKind, String, bool)> {
        let text = document.text.text();
        block
            .spans
            .iter()
            .map(|s| {
                assert_eq!(s.text, &text[s.source.start.offset..s.source.end.offset]);
                (s.kind, s.text.clone(), s.link.is_some())
            })
            .collect()
    }

    #[test]
    fn the_indent_and_the_error_are_plain_and_the_name_is_the_link() {
        let mut failed = entry("gone", true, None);
        failed.error = Some(pathlamp_fs::EntryError {
            code: 1003,
            message: "denied".into(),
        });
        let mut sub = TreeNode::new(entry("sub", true, None));
        sub.children = vec![TreeNode::new(failed)];
        let document = tree_document("/d", &[sub]);
        assert_eq!(document.text.text(), "sub/\n  gone/ [error: denied]");
        let gone = &document.blocks[0].children[0];
        assert_eq!(
            span_layout(&document, gone),
            [
                (SpanKind::Text, "  ".to_owned(), false),
                (SpanKind::Link, "gone/".to_owned(), true),
                (SpanKind::Text, " [error: denied]".to_owned(), false),
            ]
        );
        assert_eq!(
            span_layout(&document, &document.blocks[0]),
            [(SpanKind::Link, "sub/".to_owned(), true)]
        );
    }

    #[test]
    fn each_block_says_what_its_entry_is() {
        let mut failed = entry("gone", true, None);
        failed.error = Some(pathlamp_fs::EntryError {
            code: 1001,
            message: "no such directory".into(),
        });
        let mut dir_link = entry("to-dir", true, None);
        dir_link.kind = Kind::Symlink;
        let mut file_link = entry("to-file", false, None);
        file_link.kind = Kind::Symlink;
        let mut sub = TreeNode::new(entry("sub", true, None));
        sub.children = vec![TreeNode::new(entry(".env", false, None))];
        sub.expanded = true;
        let nodes = vec![
            sub,
            TreeNode::new(failed),
            TreeNode::new(dir_link),
            TreeNode::new(file_link),
            TreeNode::new(entry("odd/ [error: x]", false, None)),
        ];
        let document = tree_document("/d", &nodes);
        let entries: Vec<DirEntry> = document
            .blocks
            .iter()
            .map(|b| b.entry.clone().expect("an entry"))
            .collect();
        let at = |role, depth| DirEntry {
            role,
            depth,
            expanded: false,
            hidden: false,
            error: None,
        };
        assert_eq!(
            entries,
            [
                DirEntry {
                    expanded: true,
                    ..at(EntryRole::Directory, 0)
                },
                DirEntry {
                    error: Some("no such directory".into()),
                    ..at(EntryRole::Directory, 0)
                },
                at(EntryRole::Directory, 0),
                at(EntryRole::Symlink, 0),
                at(EntryRole::File, 0),
            ]
        );
        assert_eq!(
            document.blocks[0].children[0].entry,
            Some(DirEntry {
                hidden: true,
                ..at(EntryRole::File, 1)
            })
        );
    }

    #[test]
    fn the_root_has_no_parent() {
        assert_eq!(parent_directory("/a/b").as_deref(), Some("/a"));
        assert_eq!(parent_directory("/a").as_deref(), Some("/"));
        assert_eq!(parent_directory("/"), None);
    }
}
