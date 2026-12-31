//! `pathlamp run`, as a black box: exit status, stdout and stderr.

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

fn repo_root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn run_with_stdin(args: &[&str], stdin: &str) -> Output {
    let mut child = common::pathlamp()
        .arg("run")
        .args(args)
        .current_dir(repo_root())
        .env_remove("PATHLAMP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn run(args: &[&str]) -> Output {
    run_with_stdin(args, "")
}

fn stdout_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

fn stderr_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stderr).unwrap()
}

fn prompt_lines() -> Vec<String> {
    std::fs::read_to_string(repo_root().join("prompt.md"))
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

/// No byte a terminal would act on: ESC, DEL, a C1 control encoded as
/// UTF-8, or a bidi embedding, override or isolate.
fn assert_terminal_safe(bytes: &[u8], what: &str) {
    assert!(!bytes.contains(&0x1b), "{what}: raw ESC");
    assert!(!bytes.contains(&0x7f), "{what}: raw DEL");
    let bad: Vec<char> = String::from_utf8_lossy(bytes)
        .chars()
        .filter(|&c| {
            matches!(c,
                '\u{80}'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .collect();
    assert!(bad.is_empty(), "{what}: {bad:?}");
}

// Acceptance criteria.

#[test]
fn ping_exits_0_and_prints_a_json_result() {
    let output = run(&["rpc.ping"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_json(&output), json!({}));
    assert!(output.stderr.is_empty());
}

#[test]
fn parse_of_prompt_md_is_markdown_with_blocks() {
    let output = run(&["doc.parse", "path=prompt.md"]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    assert_eq!(result["document"]["kind"], "markdown");
    assert!(!result["document"]["blocks"].as_array().unwrap().is_empty());
}

#[test]
fn parse_of_a_text_file_has_one_block_per_line() {
    let path = "fixtures/text/cjk.txt";
    let output = run(&["doc.parse", &format!("path={path}")]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    assert_eq!(result["document"]["kind"], "text");
    let text = std::fs::read_to_string(repo_root().join(path)).unwrap();
    let blocks = result["document"]["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), text.lines().count());
}

#[test]
fn parse_of_a_source_file_has_kind_source_and_a_line_block_per_line() {
    let path = "crates/pathlamp-text/src/lib.rs";
    let output = run(&["doc.parse", &format!("path={path}")]);
    assert_eq!(output.status.code(), Some(0));
    let document = &stdout_json(&output)["document"];
    assert_eq!(document["kind"], "source");
    assert_eq!(document["language"], "rust");
    let text = std::fs::read_to_string(repo_root().join(path)).unwrap();
    let blocks = document["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), text.lines().count());
    // Block ranges are byte offsets: the line, without its terminator.
    for (block, line) in blocks.iter().zip(text.lines()) {
        let start = block["source"]["start"]["offset"].as_u64().unwrap() as usize;
        let end = block["source"]["end"]["offset"].as_u64().unwrap() as usize;
        assert_eq!(&text[start..end], line);
    }
}

#[test]
fn text_raw_prints_the_first_line_unquoted() {
    let output = run(&[
        "doc.text",
        "path=prompt.md",
        r#"range={"start":{"line":1},"end":{"line":2}}"#,
        "--raw",
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", prompt_lines()[0])
    );
}

#[test]
fn parse_of_a_missing_file_exits_1_with_error_1001_on_stderr() {
    let output = run(&["doc.parse", "path=does-not-exist.md"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = stderr_json(&output);
    assert_eq!(error["code"], 1001);
    assert_eq!(error["data"]["kind"], "doc.not_found");
}

#[test]
fn an_unknown_method_exits_1_with_error_minus_32601() {
    let output = run(&["no.such"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = stderr_json(&output);
    assert_eq!(error["code"], -32601);
    assert_eq!(error["data"]["kind"], "rpc.unknown_method");
}

#[test]
fn batch_ping_prints_one_response_line_with_id_1() {
    let output = run_with_stdin(
        &["--batch"],
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"rpc.ping\",\"params\":{}}\n",
    );
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{stdout}");
    let response: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(response, json!({"jsonrpc": "2.0", "id": 1, "result": {}}));
}

#[test]
fn hostile_fixtures_never_reach_the_terminal_raw() {
    for path in [
        "fixtures/hostile/escape-sequences.txt",
        "fixtures/hostile/c1-controls.bin",
    ] {
        let path_arg = format!("path={path}");
        for args in [
            ["doc.text", path_arg.as_str(), "--raw"].as_slice(),
            &["doc.text", &path_arg],
            &["doc.parse", &path_arg],
            &["doc.parse", &path_arg, "--raw"],
        ] {
            let output = run(args);
            assert_eq!(output.status.code(), Some(0), "{args:?}");
            assert!(!output.stdout.is_empty(), "{args:?}");
            assert_terminal_safe(&output.stdout, &format!("{args:?} stdout"));
            assert_terminal_safe(&output.stderr, &format!("{args:?} stderr"));
        }
    }
}

#[test]
fn hidden_tag_characters_never_reach_the_terminal() {
    // The fixture spells a sentence in Unicode tag characters
    // (U+E0000–U+E007F), which most terminals draw as nothing; each one
    // shows as U+FFFD (P86).
    let path_arg = "path=fixtures/hostile/tag-characters.md";
    let is_tag = |c: char| ('\u{e0000}'..='\u{e007f}').contains(&c);
    for args in [
        ["doc.text", path_arg, "--raw"].as_slice(),
        &["doc.text", path_arg],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!stdout.contains(is_tag), "{args:?}: {stdout:?}");
        assert!(!stderr.contains(is_tag), "{args:?}: {stderr:?}");
        assert!(stdout.contains("read the guide."), "{args:?}: {stdout:?}");
        assert_eq!(stdout.matches('\u{fffd}').count(), 53, "{args:?}");
    }
}

// Further behaviour.

#[test]
fn json_output_of_hostile_text_is_lossless() {
    let path = "fixtures/hostile/escape-sequences.txt";
    let output = run(&["doc.parse", &format!("path={path}")]);
    let raw = std::fs::read_to_string(repo_root().join(path)).unwrap();
    assert_eq!(stdout_json(&output)["document"]["text"]["text"], raw);
}

#[test]
fn an_error_quoting_a_hostile_path_is_escaped() {
    let path = "no-such-\u{1b}]0;title\u{7}\u{9b}31m\u{202e}\u{2066}\u{7f}.md";
    let output = run(&["doc.parse", &format!("path={path}")]);
    assert_eq!(output.status.code(), Some(1));
    assert_terminal_safe(&output.stderr, "stderr");
    assert_eq!(stderr_json(&output)["data"]["path"], path);
}

#[test]
fn a_usage_error_quoting_a_hostile_token_is_sanitised() {
    let output = run(&["rpc.ping", "\u{1b}[31m\u{9b}\u{202e}"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!output.stderr.is_empty());
    assert_terminal_safe(&output.stderr, "stderr");
}

#[test]
fn a_value_with_spaces_needs_no_quotes_inside_the_argument() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run-cli");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("my file.txt");
    std::fs::write(&file, "one\ntwo\n").unwrap();
    let output = run(&["doc.text", &format!("path={}", file.display()), "--raw"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"one\ntwo\n");
}

#[test]
fn json_flag_supplies_the_parameter_object() {
    let output = run(&[
        "doc.text",
        "--json",
        r#"{"path":"prompt.md","range":{"start":{"line":1},"end":{"line":2}}}"#,
    ]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout_json(&output),
        json!({"text": format!("{}\n", prompt_lines()[0])})
    );
}

#[test]
fn usage_errors_exit_2() {
    for args in [
        [].as_slice(),
        &["--frobnicate", "rpc.ping"],
        &["rpc.ping", "count"],
        &["rpc.ping", "Count=1"],
        &["rpc.ping", "x=1", "x=2"],
        &["Nav.Back"],
        &["rpc.ping", "--json", "[1]"],
        &["rpc.ping", "--json", "{"],
        &["doc.parse", "path=a.md", "--json", "{}"],
        &["--batch", "rpc.ping"],
        &["--batch", "--json", "{}"],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn bad_parameters_are_command_errors_exiting_1() {
    let output = run(&["doc.text", "path=prompt.md", "rnage=1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr_json(&output)["data"]["kind"], "rpc.unknown_param");
    let output = run(&[
        "doc.text",
        "path=prompt.md",
        r#"range={"start":{"line":0},"end":{"line":1}}"#,
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr_json(&output)["data"]["kind"], "doc.invalid_range");
}

#[test]
fn raw_prints_a_non_string_result_as_json() {
    let output = run(&["rpc.ping", "--raw"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"{}\n");
}

#[test]
fn batch_answers_every_line_and_skips_blank_ones() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"rpc.ping"}"#,
        "",
        "not json",
        "7",
        r#"{"jsonrpc":"2.0","id":"x","method":"no.such"}"#,
        r#"{"jsonrpc":"2.0","method":"rpc.ping"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"doc.text","params":{"path":"fixtures/hostile/escape-sequences.txt"}}"#,
    ]
    .join("\n");
    let output = run_with_stdin(&["--batch"], &input);
    assert_eq!(output.status.code(), Some(0));
    assert_terminal_safe(&output.stdout, "batch stdout");
    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(responses.len(), 5);
    assert_eq!(responses[0]["result"], json!({}));
    assert_eq!(responses[1]["error"]["code"], -32700);
    assert_eq!(responses[1]["id"], Value::Null);
    assert_eq!(responses[2]["error"]["code"], -32600);
    assert_eq!(responses[3]["id"], "x");
    assert_eq!(responses[3]["error"]["code"], -32601);
    assert_eq!(responses[4]["id"], 2);
    assert!(
        responses[4]["result"]["text"]
            .as_str()
            .unwrap()
            .contains("^[")
    );
}

#[test]
fn help_documents_the_raw_rules() {
    let output = common::pathlamp().args(["run", "--help"]).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("one per line"), "{help}");
    assert!(help.contains("exactly one field"), "{help}");
    assert!(
        help.contains("--batch") && help.contains("--json"),
        "{help}"
    );
}

#[test]
fn discover_lists_every_command_and_doc_parse_requires_path() {
    let output = run(&["rpc.discover"]);
    assert_eq!(output.status.code(), Some(0));
    let document = stdout_json(&output);
    assert!(document["api_version"].is_string());
    let methods = document["methods"].as_array().unwrap();
    let names: Vec<&str> = methods
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "bookmark.delete",
            "bookmark.jump",
            "bookmark.list",
            "bookmark.set",
            "clip.copy",
            "clip.policy",
            "config.get",
            "config.list",
            "config.reload",
            "config.set",
            "config.sources",
            "config.toggle",
            "dir.collapse",
            "dir.enter",
            "dir.expand",
            "dir.filter",
            "dir.find",
            "dir.open",
            "dir.preview",
            "dir.sibling",
            "dir.sort",
            "dir.toggle_hidden",
            "dir.up",
            "doc.blocks",
            "doc.close",
            "doc.draw",
            "doc.info",
            "doc.links",
            "doc.list",
            "doc.open",
            "doc.outline",
            "doc.parse",
            "doc.reload",
            "doc.text",
            "events.subscribe",
            "events.unsubscribe",
            "fs.classify",
            "fs.list",
            "fs.resolve",
            "fs.root",
            "fs.stat",
            "git.blame",
            "git.diff",
            "git.show",
            "git.status",
            "help.open",
            "hints.cancel",
            "hints.show",
            "hints.type",
            "job.cancel",
            "job.list",
            "job.status",
            "job.wait",
            "keys.bind",
            "keys.effective",
            "keys.feed",
            "keys.lint",
            "keys.profile",
            "keys.unbind",
            "mark.delete",
            "mark.get",
            "mark.jump",
            "mark.list",
            "mark.set",
            "nav.back",
            "nav.breadcrumbs",
            "nav.follow",
            "nav.forward",
            "nav.goto",
            "nav.history",
            "nav.jump",
            "nav.update",
            "nav.visited",
            "pane.close",
            "pane.filter",
            "pane.find",
            "pane.focus",
            "pane.list",
            "pane.move",
            "pane.open",
            "pane.pick",
            "pane.resize",
            "pane.toggle",
            "prompt.abort",
            "prompt.accept",
            "prompt.complete",
            "prompt.edit",
            "prompt.open",
            "rpc.discover",
            "rpc.ping",
            "search.abort",
            "search.accept",
            "search.clear",
            "search.files",
            "search.filter_lines",
            "search.headings",
            "search.history",
            "search.matches",
            "search.next",
            "search.prev",
            "search.recall",
            "search.start",
            "search.tree",
            "search.update",
            "sel.clear",
            "sel.extend",
            "sel.get",
            "sel.set",
            "sel.start",
            "sel.yank",
            "session.close",
            "session.info",
            "session.list",
            "session.rename",
            "sym.callees",
            "sym.callers",
            "sym.definition",
            "sym.index",
            "sym.outline",
            "sym.references",
            "sym.rules",
            "sym.search",
            "term.caps",
            "term.mouse",
            "term.suspend",
            "text.fuzzy",
            "text.search",
            "toc.collapse",
            "toc.expand",
            "user.changes",
            "user.follow",
            "user.open_editor",
            "user.open_with",
            "user.send",
            "user.send_kitty",
            "user.send_pane",
            "user.send_panes",
            "user.send_tmux",
            "user.send_wezterm",
            "user.send_zellij",
            "view.answer",
            "view.clear_link",
            "view.column",
            "view.cursor",
            "view.follow",
            "view.format",
            "view.goto",
            "view.hscroll",
            "view.info",
            "view.record",
            "view.record_step",
            "view.redraw",
            "view.render",
            "view.resize",
            "view.scroll",
            "view.send",
            "view.wrap",
        ]
    );
    let parse = methods.iter().find(|m| m["name"] == "doc.parse").unwrap();
    assert_eq!(parse["x-params-schema"]["required"], json!(["path"]));
}

fn origins(response: &Value) -> Vec<(String, String)> {
    response["result"]["bindings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b["keys"].as_str().unwrap().to_string(),
                b["origin"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn keys_profile_then_effective_in_one_batch_reflects_the_emacs_profile() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"keys.effective","params":{"context":"document"}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"keys.profile","params":{"name":"emacs"}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"keys.effective","params":{"context":"document"}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"keys.bind","params":{"context":"document","keys":"Ctrl-O","command":"a.b"}}"#,
    ]
    .join("\n");
    let output = run_with_stdin(&["--batch"], &input);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 4, "{stdout}");
    let vi = origins(&lines[0]);
    assert!(vi.contains(&("b".into(), "profile:vi".into())));
    assert_eq!(lines[1]["result"], json!({}));
    let emacs = origins(&lines[2]);
    assert!(emacs.contains(&("ctrl-v".into(), "profile:emacs".into())));
    assert!(!emacs.iter().any(|(k, _)| k == "b"));
    assert!(emacs.contains(&("pgdn".into(), "base".into())));
    assert_eq!(lines[3]["error"]["code"], -32602);
    assert_eq!(lines[3]["error"]["data"]["kind"], "keys.invalid_notation");
}

#[test]
fn keys_effective_through_run_as_markdown_is_a_cheat_sheet() {
    let output = run(&["keys.effective", "context=document", "format=markdown"]);
    assert_eq!(output.status.code(), Some(0));
    let markdown = stdout_json(&output)["markdown"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(markdown.starts_with("## document\n"), "{markdown}");
    assert!(
        markdown.contains("| `H`, `ctrl-o`, `left` | `nav.back` |"),
        "{markdown}"
    );
}

#[test]
fn keys_effective_through_run_lists_base_bindings_with_their_origin() {
    let output = run(&["keys.effective", "context=document"]);
    assert_eq!(output.status.code(), Some(0));
    let bindings = stdout_json(&output)["bindings"].clone();
    let pgdn = bindings
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["keys"] == "pgdn")
        .unwrap();
    assert_eq!(pgdn["origin"], "base");
    assert_eq!(pgdn["context"], "document");
}

#[test]
fn keys_lint_through_run_exits_zero_with_an_empty_error_list() {
    let output = run(&["keys.lint"]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout_json(&output);
    assert_eq!(report["errors"], json!([]));
    assert!(!report["info"].as_array().unwrap().is_empty());
    let output = run(&["keys.lint", r#"profiles=["less"]"#]);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn keys_lint_through_run_fails_for_a_profile_it_cannot_check() {
    let output = run(&["keys.lint", r#"profiles=["nano"]"#]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr_json(&output)["data"]["kind"], "keys.unknown_profile");
}

#[test]
fn keys_feed_g_g_through_run_reports_the_dispatched_command() {
    let output = run(&["keys.feed", "keys=g g"]);
    assert_eq!(output.status.code(), Some(0));
    let dispatched = stdout_json(&output)["dispatched"].clone();
    assert_eq!(dispatched.as_array().unwrap().len(), 1);
    assert_eq!(dispatched[0]["command"], "view.goto target=line value=1");
    // The command exists; `pathlamp run` has no client, so no view.
    assert_eq!(dispatched[0]["error"]["code"], 1006);
}

#[test]
fn links_of_a_markdown_file_lists_id_kind_and_target() {
    let output = run(&["doc.links", "path=fixtures/markdown/links.md"]);
    assert_eq!(output.status.code(), Some(0));
    let links = &stdout_json(&output)["links"];
    let first = &links[0];
    assert_eq!(first["id"], "l1");
    assert_eq!(first["kind"], "explicit");
    assert_eq!(first["target"], "https://example.com/a");
    assert_eq!(links.as_array().unwrap().len(), 14);
    assert_eq!(links[11]["kind"], "footnote");
}

#[test]
fn implicit_paths_through_run_list_the_detected_targets() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-run-implicit-")
        .tempdir()
        .unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir_all(base.join(".git")).unwrap();
    std::fs::create_dir_all(base.join("docs")).unwrap();
    std::fs::write(base.join("docs/architecture.md"), "# Architecture\n").unwrap();
    std::fs::write(
        base.join("notes.md"),
        "See (docs/architecture.md), not docs/gone.md or https://example.com/x.md.\n",
    )
    .unwrap();
    let path = format!("path={}", base.join("notes.md").display());
    let output = run(&["doc.links", &path]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    assert_eq!(result["complete"], true);
    let targets: Vec<&str> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["docs/architecture.md"]);
}

#[test]
fn a_bare_name_through_run_lists_the_file_it_resolves_to() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-run-basename-")
        .tempdir()
        .unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir_all(base.join(".git")).unwrap();
    std::fs::create_dir_all(base.join("docs")).unwrap();
    std::fs::write(base.join("docs/command-api.md"), "# API\n").unwrap();
    std::fs::write(base.join("notes.md"), "See command-api.md and nope.md.\n").unwrap();
    let path = format!("path={}", base.join("notes.md").display());
    let output = run(&["doc.links", &path]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    let targets: Vec<&str> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["docs/command-api.md"]);
}

#[test]
fn line_suffixes_through_run_give_targets_with_lines_that_resolve() {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-run-suffix-")
        .tempdir()
        .unwrap();
    let base = std::fs::canonicalize(tmp.path()).unwrap();
    std::fs::create_dir_all(base.join(".git")).unwrap();
    std::fs::create_dir_all(base.join("docs")).unwrap();
    let lines: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    std::fs::write(base.join("docs/architecture.md"), lines).unwrap();
    std::fs::write(
        base.join("notes.md"),
        "See docs/architecture.md:40, docs/architecture.md#L41 and docs/architecture.md (42, 5) and docs/architecture.md line 43.\n",
    )
    .unwrap();
    let notes = base.join("notes.md");
    let output = run(&["doc.links", &format!("path={}", notes.display())]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    let targets: Vec<&str> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["kind"] == "implicit-path")
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "docs/architecture.md:40",
            "docs/architecture.md:41",
            "docs/architecture.md:42:5",
            "docs/architecture.md:43"
        ]
    );
    for (target, line) in targets.iter().zip(40..) {
        let output = run(&[
            "fs.resolve",
            &format!("target={target}"),
            &format!("from={}", notes.display()),
        ]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(stdout_json(&output)["pos"]["line"], line);
    }
}

#[test]
fn links_check_through_run_marks_the_broken_links_only() {
    let output = run(&["doc.links", "path=fixtures/markdown/links.md", "check=true"]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    let links = result["links"].as_array().unwrap();
    assert!(links.iter().all(|l| l["broken"].is_boolean()));
    let broken: Vec<&str> = links
        .iter()
        .filter(|l| l["broken"] == true)
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert!(broken.contains(&"docs/guide.md"), "{broken:?}");
    assert!(broken.contains(&"img/pic.png"), "{broken:?}");
    assert!(
        !broken.iter().any(|t| t.starts_with("http")),
        "external URLs are never broken: {broken:?}"
    );
}

#[test]
fn outline_of_idea_review_lists_headings_with_levels_in_order() {
    let output = run(&["doc.outline", "path=idea-review.md"]);
    assert_eq!(output.status.code(), Some(0));
    let result = stdout_json(&output);
    let headings = result["headings"].as_array().unwrap();
    assert!(!headings.is_empty());
    assert_eq!(headings[0]["level"], 1);
    let text = std::fs::read_to_string(repo_root().join("idea-review.md")).unwrap();
    let expected: Vec<usize> = text
        .lines()
        .filter(|l| l.starts_with('#'))
        .map(|l| l.chars().take_while(|&c| c == '#').count())
        .collect();
    let levels: Vec<usize> = headings
        .iter()
        .map(|h| h["level"].as_u64().unwrap() as usize)
        .collect();
    assert_eq!(levels, expected);
}

/// A command that runs `program` in a new session, with no controlling
/// terminal: under `setsid`, or through perl where there is none (macOS).
fn in_a_new_session(program: &Path) -> Command {
    let path = std::env::var_os("PATH").unwrap_or_default();
    if std::env::split_paths(&path).any(|dir| dir.join("setsid").is_file()) {
        let mut command = common::command("setsid");
        command.arg(program);
        return command;
    }
    let mut command = common::command("perl");
    command
        .args(["-MPOSIX", "-e", "POSIX::setsid(); exec @ARGV"])
        .arg(program);
    command
}

#[test]
fn suspend_without_a_terminal_is_1006_even_without_job_control() {
    // A new session leaves the process with no controlling terminal and no
    // job-control shell, as on a CI runner: having no terminal is the
    // more basic answer.
    let output = in_a_new_session(Path::new(env!("CARGO_BIN_EXE_pathlamp")))
        .args(["run", "term.suspend"])
        .current_dir(repo_root())
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = stderr_json(&output);
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal");
}

#[test]
fn term_mouse_without_a_terminal_reports_reporting_off() {
    let output = run(&["term.mouse"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout_json(&output), json!({ "enabled": false }));
}

#[test]
fn term_mouse_turning_reporting_on_or_off_without_a_terminal_is_1006() {
    for enabled in ["enabled=true", "enabled=false"] {
        let output = run(&["term.mouse", enabled]);
        assert_eq!(output.status.code(), Some(1), "{enabled}: {output:?}");
        let error = stderr_json(&output);
        assert_eq!(error["code"], 1006, "{error}");
        assert_eq!(error["data"]["kind"], "term.no_terminal");
    }
}

#[test]
fn term_mouse_toggle_without_a_terminal_is_1006() {
    let output = run(&["term.mouse", "toggle=true"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let error = stderr_json(&output);
    assert_eq!(error["code"], 1006, "{error}");
    assert_eq!(error["data"]["kind"], "term.no_terminal");
}

#[test]
fn term_mouse_toggle_together_with_enabled_is_invalid_params() {
    let output = run(&["term.mouse", "toggle=true", "enabled=false"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(stderr_json(&output)["code"], -32602);
}

#[test]
fn config_list_prints_valid_json_with_every_option() {
    let output = run(&["config.list"]);
    assert!(output.status.success(), "{output:?}");
    let list = stdout_json(&output);
    assert!(!list["options"].as_array().unwrap().is_empty());
}

#[test]
fn text_search_prints_the_same_ranges_as_the_dispatcher() {
    let path = "fixtures/text/prose.txt";
    let output = run(&["text.search", &format!("path={path}"), "pattern=markless"]);
    assert_eq!(output.status.code(), Some(0));
    let in_process = pathlamp_core::Session::new()
        .dispatch(
            "text.search",
            json!({"path": repo_root().join(path), "pattern": "markless"}),
        )
        .unwrap();
    assert_eq!(stdout_json(&output), in_process);
}

#[test]
fn text_fuzzy_prints_the_same_matches_as_the_dispatcher() {
    let output = run(&[
        "text.fuzzy",
        "pattern=arch",
        r#"candidates=["docs/command-api.md","docs/architecture.md"]"#,
    ]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let in_process = pathlamp_core::Session::new()
        .dispatch(
            "text.fuzzy",
            json!({"pattern": "arch", "candidates": ["docs/command-api.md", "docs/architecture.md"]}),
        )
        .unwrap();
    assert_eq!(stdout_json(&output), in_process);
    assert_eq!(in_process["matches"][0]["index"], 1);
}

#[test]
fn text_search_of_an_invalid_regex_exits_with_the_error_on_stderr() {
    let output = run(&[
        "text.search",
        "path=fixtures/text/prose.txt",
        "pattern=(",
        "mode=regex",
    ]);
    assert_ne!(output.status.code(), Some(0));
    let error = stderr_json(&output);
    assert_eq!(error["code"], -32602);
    assert_eq!(error["data"]["kind"], "search.invalid_pattern");
}

#[test]
fn doc_blocks_says_which_breaks_are_hard() {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-run-breaks-")
        .tempdir()
        .unwrap();
    let file = dir.path().join("breaks.md");
    std::fs::write(&file, "soft\nspaces  \nbackslash\\\nend\n").unwrap();
    let path = format!("path={}", file.display());
    let output = run(&["doc.blocks", &path]);
    assert_eq!(output.status.code(), Some(0));
    let blocks = stdout_json(&output);
    let spans = blocks["blocks"][0]["spans"].as_array().unwrap();
    let breaks: Vec<&Value> = spans.iter().filter(|s| s["kind"] == "break").collect();
    let hard: Vec<&Value> = breaks.iter().map(|s| &s["hard"]).collect();
    assert_eq!(hard, [&json!(false), &json!(true), &json!(true)]);
    assert!(
        spans
            .iter()
            .filter(|s| s["kind"] != "break")
            .all(|s| s.get("hard").is_none())
    );
}

mod config_files {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> tempfile::TempDir {
        let dir = tempfile::Builder::new()
            .prefix(&format!("pathlamp-run-cfg-{name}-"))
            .tempdir()
            .unwrap();
        fs::create_dir_all(dir.path().join("xdg/pathlamp")).unwrap();
        dir
    }

    /// `pathlamp [PRE...] run ARGS` with HOME and XDG_CONFIG_HOME inside
    /// `dir`, so that the user's real configuration is never read.
    fn run_in(dir: &Path, pre: &[&str], env: &[(&str, &str)], args: &[&str]) -> Output {
        let mut command = common::pathlamp();
        command
            .args(pre)
            .arg("run")
            .args(args)
            .env("HOME", dir)
            .env("XDG_CONFIG_HOME", dir.join("xdg"))
            .env_remove("PATHLAMP_CONFIG")
            .env_remove("PATHLAMP")
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn wrap(dir: &Path, pre: &[&str], env: &[(&str, &str)]) -> Value {
        let output = run_in(dir, pre, env, &["config.get", "name=view.wrap"]);
        assert_eq!(output.status.code(), Some(0));
        stdout_json(&output)
    }

    #[test]
    fn no_file_anywhere_lists_every_option_at_its_default() {
        let tmp = scratch("none");
        let dir = tmp.path();
        let output = run_in(dir, &[], &[], &["config.list"]);
        assert_eq!(output.status.code(), Some(0));
        let list = stdout_json(&output);
        let options = list["options"].as_array().unwrap();
        assert!(!options.is_empty());
        for o in options {
            assert_eq!(o["value"], o["default"], "{o}");
        }
        assert!(output.stderr.is_empty());
    }

    #[test]
    fn the_xdg_file_is_read() {
        let tmp = scratch("xdg");
        let dir = tmp.path();
        fs::write(dir.join("xdg/pathlamp/config.toml"), "view.wrap = false\n").unwrap();
        assert_eq!(wrap(dir, &[], &[]), json!(false));
    }

    #[test]
    fn a_broken_file_still_starts_and_names_file_and_line_on_stderr() {
        let tmp = scratch("broken");
        let dir = tmp.path();
        let file = dir.join("xdg/pathlamp/config.toml");
        fs::write(&file, "view.wrap = false\nx = = 1\n").unwrap();
        let output = run_in(dir, &[], &[], &["config.get", "name=view.wrap"]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(stdout_json(&output), json!(true));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains(file.to_str().unwrap()), "{stderr}");
        assert!(stderr.contains(":2:"), "{stderr}");
    }

    #[test]
    fn a_user_key_binding_runs_view_scroll_and_shows_origin_user() {
        let tmp = scratch("userkeys");
        let dir = tmp.path();
        fs::write(
            dir.join("xdg/pathlamp/config.toml"),
            "[keys.document]\n\"ctrl-j\" = \"view.scroll unit=line count=5\"\nj = \"\"\n",
        )
        .unwrap();
        let output = run_in(dir, &[], &[], &["keys.feed", "keys=ctrl-j"]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout_json(&output)["dispatched"][0]["command"],
            "view.scroll count=5 unit=line"
        );
        let output = run_in(dir, &[], &[], &["keys.effective", "context=document"]);
        let effective = stdout_json(&output);
        let bindings = effective["bindings"].as_array().unwrap();
        let find = |keys: &str| bindings.iter().find(|b| b["keys"] == keys);
        assert_eq!(find("ctrl-j").unwrap()["origin"], "user");
        assert!(find("j").is_none());
    }

    #[test]
    fn a_bad_user_key_binding_is_reported_with_file_and_line_on_stderr() {
        let tmp = scratch("badkeys");
        let dir = tmp.path();
        fs::write(
            dir.join("xdg/pathlamp/config.toml"),
            "[keys.document]\nx = \"no.such.command\"\n",
        )
        .unwrap();
        let output = run_in(dir, &[], &[], &["keys.effective"]);
        assert_eq!(output.status.code(), Some(0));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("config.toml:2"), "{stderr}");
        assert!(stderr.contains("no.such.command"), "{stderr}");
    }

    #[test]
    fn the_flag_replaces_the_discovered_location() {
        let tmp = scratch("flag");
        let dir = tmp.path();
        let (a, b) = (dir.join("a.toml"), dir.join("b.toml"));
        fs::write(&a, "view.wrap = false\n").unwrap();
        fs::write(&b, "view.wrap = true\n").unwrap();
        fs::write(dir.join("xdg/pathlamp/config.toml"), "view.wrap = false\n").unwrap();
        assert_eq!(
            wrap(dir, &["--config", a.to_str().unwrap()], &[]),
            json!(false)
        );
        assert_eq!(
            wrap(dir, &["--config", b.to_str().unwrap()], &[]),
            json!(true)
        );
    }

    #[test]
    fn the_environment_is_honoured_and_the_flag_wins() {
        let tmp = scratch("env");
        let dir = tmp.path();
        let (a, b) = (dir.join("a.toml"), dir.join("b.toml"));
        fs::write(&a, "view.wrap = false\n").unwrap();
        fs::write(&b, "view.wrap = true\n").unwrap();
        let env = [("PATHLAMP_CONFIG", a.to_str().unwrap())];
        assert_eq!(wrap(dir, &[], &env), json!(false));
        assert_eq!(
            wrap(dir, &["--config", b.to_str().unwrap()], &env),
            json!(true)
        );
    }

    #[test]
    fn a_profile_flag_layers_over_the_base_and_sources_name_every_file() {
        let tmp = scratch("profile");
        let dir = tmp.path();
        let cfg = dir.join("xdg/pathlamp");
        fs::create_dir_all(cfg.join("profiles")).unwrap();
        fs::write(cfg.join("base.toml"), "view.wrap = false\n").unwrap();
        fs::write(cfg.join("profiles/dark.toml"), "tui.breadcrumbs = false\n").unwrap();
        assert_eq!(wrap(dir, &["--profile", "dark"], &[]), json!(false));
        let output = run_in(dir, &["--profile", "dark"], &[], &["config.sources"]);
        assert_eq!(output.status.code(), Some(0));
        let sources = stdout_json(&output);
        let find = |name: &str| {
            sources["sources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["name"] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(find("view.wrap")["layer"], "base");
        assert_eq!(
            find("tui.breadcrumbs")["file"],
            cfg.join("profiles/dark.toml").to_str().unwrap()
        );
        assert_eq!(find("search.case")["layer"], "built-in");
        let listed = stdout_json(&run_in(dir, &[], &[], &["config.list"]));
        assert_eq!(
            listed["options"].as_array().unwrap().len(),
            sources["sources"].as_array().unwrap().len()
        );
    }

    fn get(dir: &Path, pre: &[&str], env: &[(&str, &str)], name: &str) -> Value {
        let output = run_in(dir, pre, env, &["config.get", &format!("name={name}")]);
        assert_eq!(output.status.code(), Some(0));
        stdout_json(&output)
    }

    #[test]
    fn pathlamp_flags_set_their_options() {
        let tmp = scratch("flags");
        let dir = tmp.path();
        let env = [("PATHLAMP", "-N")];
        assert_eq!(get(dir, &[], &env, "view.line_numbers"), json!(true));
        assert_eq!(get(dir, &[], &[], "view.line_numbers"), json!(false));
        let env = [("PATHLAMP", "-NS")];
        assert_eq!(get(dir, &[], &env, "view.line_numbers"), json!(true));
        assert_eq!(get(dir, &[], &env, "view.wrap"), json!(false));
    }

    #[test]
    fn an_unknown_flag_starts_anyway_and_is_reported_once() {
        let tmp = scratch("unknown");
        let dir = tmp.path();
        let env = [("PATHLAMP", "-NZ")];
        let output = run_in(dir, &[], &env, &["config.get", "name=view.line_numbers"]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(stdout_json(&output), json!(true));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert_eq!(stderr.matches("-Z").count(), 1, "{stderr}");
        assert!(stderr.starts_with("pathlamp: PATHLAMP: "), "{stderr}");
    }

    #[test]
    fn the_command_line_overrides_the_environment() {
        let tmp = scratch("override");
        let dir = tmp.path();
        let env = [("PATHLAMP", "-S")];
        assert_eq!(get(dir, &[], &env, "view.wrap"), json!(false));
        let pre = ["--set", "view.wrap=true"];
        assert_eq!(get(dir, &pre, &env, "view.wrap"), json!(true));
        let output = run_in(dir, &pre, &env, &["config.sources"]);
        let sources = stdout_json(&output);
        let layer = |name: &str| {
            sources["sources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["name"] == name)
                .unwrap()["layer"]
                .clone()
        };
        assert_eq!(layer("view.wrap"), "command-line");
    }

    #[test]
    fn sources_tell_the_environment_from_a_file() {
        let tmp = scratch("sources");
        let dir = tmp.path();
        fs::write(dir.join("xdg/pathlamp/config.toml"), "view.wrap = false\n").unwrap();
        let env = [("PATHLAMP", "-N")];
        let output = run_in(dir, &[], &env, &["config.sources"]);
        let sources = stdout_json(&output);
        let find = |name: &str| {
            sources["sources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["name"] == name)
                .unwrap()
                .clone()
        };
        assert_eq!(find("view.line_numbers")["layer"], "environment");
        assert!(find("view.line_numbers").get("file").is_none());
        assert_eq!(find("view.wrap")["layer"], "user");
    }

    #[test]
    fn a_bad_set_is_reported_on_stderr_and_startup_proceeds() {
        let tmp = scratch("badset");
        let dir = tmp.path();
        let output = run_in(
            dir,
            &["--set", "view.wrap=3"],
            &[],
            &["config.get", "name=view.wrap"],
        );
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(stdout_json(&output), json!(true));
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.starts_with("pathlamp: --set: "), "{stderr}");
    }

    #[test]
    fn raw_control_flag_does_not_let_an_escape_through() {
        let tmp = scratch("raw");
        let dir = tmp.path();
        let fixture = repo_root().join("fixtures/hostile/escape-sequences.txt");
        let path = format!("path={}", fixture.display());
        let env = [("PATHLAMP", "-R")];
        assert_eq!(get(dir, &[], &env, "view.raw_control"), json!(true));
        for extra in [None, Some("--raw")] {
            let mut args = vec!["doc.text", path.as_str()];
            args.extend(extra);
            let output = run_in(dir, &[], &env, &args);
            assert_eq!(output.status.code(), Some(0));
            assert!(!output.stdout.is_empty());
            assert_terminal_safe(&output.stdout, "doc.text with PATHLAMP=-R");
        }
    }
}

#[test]
fn doc_open_on_a_directory_opens_the_directory_document_dir_open_lists() {
    let listed = run(&["dir.open", "path=plan"]);
    assert_eq!(listed.status.code(), Some(0));
    let listed = stdout_json(&listed)["document"]["blocks"]
        .as_array()
        .unwrap()
        .len();
    assert!(listed > 0);
    for path in ["path=plan", "path=plan/"] {
        let output = run(&["doc.open", path]);
        assert_eq!(output.status.code(), Some(0), "{path}");
        let info = stdout_json(&output);
        assert_eq!(info["kind"], "directory", "{path}");
        assert_eq!(info["blocks"], listed, "{path}");
    }
}

#[test]
fn doc_open_on_dot_opens_the_working_directory() {
    let output = run(&["doc.open", "path=."]);
    assert_eq!(output.status.code(), Some(0));
    let info = stdout_json(&output);
    assert_eq!(info["kind"], "directory");
    assert_eq!(
        info["path"],
        repo_root().canonicalize().unwrap().to_str().unwrap()
    );
}

#[test]
fn the_command_prompt_runs_a_typed_line_in_one_batch() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"prompt.open","params":{"kind":"command"}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"prompt.edit","params":{"action":"insert","text":"rpc.ping"}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"prompt.accept","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"prompt.accept","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"prompt.open","params":{"kind":"command"}}"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"prompt.abort","params":{}}"#,
    ]
    .join("\n");
    let output = run_with_stdin(&["--batch"], &input);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 6, "{stdout}");
    assert_eq!(lines[2]["result"], json!({}), "{stdout}");
    assert_eq!(lines[3]["error"]["code"], 1002, "the prompt closed");
    assert_eq!(lines[5]["result"], json!({}), "{stdout}");
}

#[test]
fn help_open_through_run_returns_the_help_document() {
    let output = run(&["help.open"]);
    assert_eq!(output.status.code(), Some(0));
    let info = stdout_json(&output);
    assert_eq!(info["path"], "help:keys");
    assert_eq!(info["kind"], "help");
    let output = run(&["help.open", "context=toc", "columns=3"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_json(&output)["kind"], "help");
}

#[test]
fn help_open_through_run_refuses_five_columns() {
    let output = run(&["help.open", "columns=5"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr_json(&output)["code"], -32602);
}

#[test]
fn help_open_then_doc_text_in_one_batch_is_the_reference() {
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"help.open","params":{}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"doc.text","params":{}}"#,
    ]
    .join("\n");
    let output = run_with_stdin(&["--batch"], &input);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let text = lines[1]["result"]["text"].as_str().unwrap();
    assert!(text.contains("## document\n"), "{text}");
    assert!(text.contains("`view.scroll unit=page`"), "{text}");
}

/// The key sheet of `help.open columns=<columns>` in a fresh core: the
/// cells of its table read down each pair of columns in turn, empty
/// pairs left out, and how many pairs it has.
fn key_sheet(columns: u8) -> (Vec<(String, String)>, usize) {
    fn plain(spans: &Value) -> String {
        spans
            .as_array()
            .into_iter()
            .flatten()
            .map(|span| match span.get("children") {
                Some(children) => plain(children),
                None => span["text"].as_str().unwrap_or_default().to_owned(),
            })
            .collect()
    }
    let input = [
        format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"help.open","params":{{"columns":{columns}}}}}"#
        ),
        r#"{"jsonrpc":"2.0","id":2,"method":"doc.blocks"}"#.to_owned(),
    ]
    .join("\n");
    let output = run_with_stdin(&["--batch"], &input);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let blocks: Value = serde_json::from_str(stdout.lines().nth(1).unwrap()).unwrap();
    let table = blocks["result"]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["kind"] == "table")
        .unwrap_or_else(|| panic!("columns={columns}: the help has a sheet"));
    let rows = table["rows"].as_array().unwrap();
    let pairs = rows[0].as_array().unwrap().len() / 2;
    let mut cells = Vec::new();
    for pair in 0..pairs {
        for row in rows {
            let (key, text) = (plain(&row[2 * pair]), plain(&row[2 * pair + 1]));
            if !(key.is_empty() && text.is_empty()) {
                cells.push((key, text));
            }
        }
    }
    (cells, pairs)
}

#[test]
fn help_open_with_three_columns_and_with_one_holds_the_same_entries_in_the_same_group_order() {
    let (three, pairs) = key_sheet(3);
    assert_eq!(pairs, 3);
    let (one, pairs) = key_sheet(1);
    assert_eq!(pairs, 1);
    assert_eq!(three, one);
    let titles: Vec<&str> = one
        .iter()
        .filter(|(key, _)| key.is_empty())
        .map(|(_, title)| title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Move",
            "Search",
            "Links & history",
            "Panes",
            "Select",
            "View",
            "Session"
        ]
    );
    assert!(one.contains(&("j".to_owned(), "line down".to_owned())));
    assert_eq!(one.len(), 58 + 7);
}

#[test]
fn batch_answers_an_over_long_line_with_request_too_large_and_goes_on() {
    let limit = pathlamp_command::MAX_REQUEST_LINE;
    let ping = |id: &str, pad: usize| {
        format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"{id}\",\"method\":\"rpc.ping\",\"pad\":\"{}\"}}",
            "y".repeat(pad)
        )
    };
    // One line of exactly the limit (padded through an unused member,
    // so the response stays small), then one over.
    let at_limit = ping("first", limit - ping("first", 0).len());
    assert_eq!(at_limit.len(), limit);
    let input = format!(
        "{}\n{}\n{}\n",
        at_limit,
        "z".repeat(limit + 1),
        ping("last", 0)
    );
    let output = run_with_stdin(&["--batch"], &input);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3, "{stdout:.200}");
    assert!(lines[0]["result"].is_object());
    assert_eq!(lines[1]["id"], Value::Null);
    assert_eq!(lines[1]["error"]["code"], -32600);
    assert_eq!(lines[1]["error"]["data"]["kind"], "rpc.request_too_large");
    assert_eq!(
        lines[2],
        json!({"jsonrpc": "2.0", "id": "last", "result": {}})
    );
}
