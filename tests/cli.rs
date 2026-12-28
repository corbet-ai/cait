// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Integration tests for the `cait` CLI (`check`, `list`, `render`).
//!
//! Fixtures are hand-written TOML strings written to `tempfile::TempDir`.
//! Any secret-shaped test value is assembled at run time from pieces on
//! separate lines (RULES.md). Fake hosts use `.invalid` documentation names.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

const TWO_TOOLS_TOML: &str = r#"
[[tools]]
id = "status-endpoint"
kind = "other"
title = "Status endpoint"
transport = "http"
url = "https://example.invalid/status"
env = ["STATUS_TOKEN"]
tools = ["ping"]

[[tools]]
id = "docs-mcp"
kind = "mcp"
title = "Documentation server"
transport = "stdio"
command = "docs-mcp-server"
args = ["--root", "docs"]
env = ["DOCS_REGION", "DOCS_API_KEY"]
tools = ["search", "fetch"]
"#;

fn write_registry(dir: &TempDir, name: &str, content: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, content).expect("write registry fixture");
    path
}

fn cait() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cait"))
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).expect("stdout is utf8")
}

fn stderr_str(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).expect("stderr is utf8")
}

#[test]
fn check_ok_and_json() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_registry(&dir, "tools.toml", TWO_TOOLS_TOML);

    let human = cait()
        .arg("--registry")
        .arg(&path)
        .arg("check")
        .output()
        .expect("run cait check");
    assert_eq!(human.status.code(), Some(0));
    assert_eq!(stdout_str(&human), "ok: 2 tool connection(s)\n");
    assert_eq!(stderr_str(&human), "");

    let json_out = cait()
        .arg("check")
        .arg("--registry")
        .arg(&path)
        .arg("--json")
        .output()
        .expect("run cait check --json");
    assert_eq!(json_out.status.code(), Some(0));
    assert_eq!(stderr_str(&json_out), "");
    let parsed: Value = serde_json::from_slice(&json_out.stdout).expect("valid check json");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["count"], 2);
    assert_eq!(
        parsed["ids"],
        serde_json::json!(["docs-mcp", "status-endpoint"])
    );

    // Default `--registry` resolves `tools.toml` relative to the current directory.
    let default_out = cait()
        .current_dir(dir.path())
        .arg("check")
        .output()
        .expect("run cait check with default registry");
    assert_eq!(default_out.status.code(), Some(0));
    assert_eq!(stdout_str(&default_out), "ok: 2 tool connection(s)\n");
}

#[test]
fn check_invalid_exit1() {
    let dir = TempDir::new().expect("tempdir");
    let dup = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"

[[tools]]
id = "docs-mcp"
kind = "other"
transport = "http"
url = "https://example.invalid/status"
"#;
    let dup_path = write_registry(&dir, "dup.toml", dup);

    let human = cait()
        .arg("--registry")
        .arg(&dup_path)
        .arg("check")
        .output()
        .expect("run cait check on duplicate id");
    assert_eq!(human.status.code(), Some(1));
    assert_eq!(stdout_str(&human), "");
    assert_eq!(stderr_str(&human), "cait: duplicate-id: docs-mcp\n");

    let json_out = cait()
        .arg("--registry")
        .arg(&dup_path)
        .arg("check")
        .arg("--json")
        .output()
        .expect("run cait check --json on duplicate id");
    assert_eq!(json_out.status.code(), Some(1));
    assert_eq!(stdout_str(&json_out), "");
    assert_eq!(stderr_str(&json_out), "cait: duplicate-id: docs-mcp\n");

    // Secret-shaped fixture assembled at run time from separate pieces.
    let piece_a = "sk-";
    let piece_b = "fixture";
    let piece_c = "0123456789abcdef";
    let fake_secret = [piece_a, piece_b, piece_c].concat();
    let secret_toml = format!(
        r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--flag", "{fake_secret}"]
"#
    );
    let secret_path = write_registry(&dir, "secret.toml", &secret_toml);
    let secret_out = cait()
        .arg("--registry")
        .arg(&secret_path)
        .arg("check")
        .arg("--json")
        .output()
        .expect("run cait check on secret-shaped arg");
    assert_eq!(secret_out.status.code(), Some(1));
    assert_eq!(stdout_str(&secret_out), "");
    let err = stderr_str(&secret_out);
    assert!(err.contains("secret-shaped"), "unexpected stderr: {err:?}");
    assert!(
        !err.contains(&fake_secret),
        "stderr must not echo secret value: {err:?}"
    );
}

#[test]
fn check_missing_file_exit2() {
    let dir = TempDir::new().expect("tempdir");
    let missing = dir.path().join("nonexistent.toml");

    let out = cait()
        .arg("--registry")
        .arg(&missing)
        .arg("check")
        .output()
        .expect("run cait check on missing file");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(stdout_str(&out), "");
    assert_eq!(stderr_str(&out), "cait: parse: nonexistent.toml\n");
}

#[test]
fn list_filters() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_registry(&dir, "tools.toml", TWO_TOOLS_TOML);
    let sentinel = "SENTINEL_ENV_VALUE_DO_NOT_LEAK_9481";

    let all_human = cait()
        .env("DOCS_API_KEY", sentinel)
        .env("STATUS_TOKEN", sentinel)
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .output()
        .expect("run cait list");
    assert_eq!(all_human.status.code(), Some(0));
    let out = stdout_str(&all_human);
    let err = stderr_str(&all_human);
    assert_eq!(err, "");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0],
        "docs-mcp\tmcp\tstdio\tdocs-mcp-server\tDOCS_REGION,DOCS_API_KEY\t2"
    );
    assert_eq!(
        lines[1],
        "status-endpoint\tother\thttp\thttps://example.invalid/status\tSTATUS_TOKEN\t1"
    );
    assert!(!out.contains(sentinel));
    assert!(!err.contains(sentinel));

    let kind_mcp = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--kind")
        .arg("mcp")
        .output()
        .expect("run cait list --kind mcp");
    assert_eq!(kind_mcp.status.code(), Some(0));
    assert_eq!(
        stdout_str(&kind_mcp),
        "docs-mcp\tmcp\tstdio\tdocs-mcp-server\tDOCS_REGION,DOCS_API_KEY\t2\n"
    );

    let kind_other = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--kind")
        .arg("other")
        .output()
        .expect("run cait list --kind other");
    assert_eq!(kind_other.status.code(), Some(0));
    assert_eq!(
        stdout_str(&kind_other),
        "status-endpoint\tother\thttp\thttps://example.invalid/status\tSTATUS_TOKEN\t1\n"
    );

    let filtered = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--kind")
        .arg("mcp")
        .arg("--transport")
        .arg("stdio")
        .output()
        .expect("run cait list filtered");
    assert_eq!(filtered.status.code(), Some(0));
    assert_eq!(
        stdout_str(&filtered),
        "docs-mcp\tmcp\tstdio\tdocs-mcp-server\tDOCS_REGION,DOCS_API_KEY\t2\n"
    );

    let no_match = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--kind")
        .arg("mcp")
        .arg("--transport")
        .arg("sse")
        .output()
        .expect("run cait list no match");
    assert_eq!(no_match.status.code(), Some(0));
    assert_eq!(stdout_str(&no_match), "");

    let json_out = cait()
        .env("DOCS_API_KEY", sentinel)
        .env("STATUS_TOKEN", sentinel)
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--json")
        .output()
        .expect("run cait list --json");
    assert_eq!(json_out.status.code(), Some(0));
    let json_text = stdout_str(&json_out);
    assert!(!json_text.contains(sentinel));
    assert!(!stderr_str(&json_out).contains(sentinel));
    let parsed: Value = serde_json::from_str(&json_text).expect("valid list json");
    let items = parsed.as_array().expect("list json is array");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], "docs-mcp");
    assert_eq!(items[0]["kind"], "mcp");
    assert_eq!(items[0]["transport"], "stdio");
    assert_eq!(items[0]["command"], "docs-mcp-server");
    assert!(items[0]["url"].is_null());
    assert_eq!(
        items[0]["env"],
        serde_json::json!(["DOCS_REGION", "DOCS_API_KEY"])
    );
    assert_eq!(items[0]["tools"], serde_json::json!(["search", "fetch"]));
    assert_eq!(items[1]["id"], "status-endpoint");
    assert!(items[1]["command"].is_null());
    assert_eq!(items[1]["url"], "https://example.invalid/status");

    let bad_kind = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--kind")
        .arg("bogus")
        .output()
        .expect("run cait list --kind bogus");
    assert_eq!(bad_kind.status.code(), Some(2));

    let bad_transport = cait()
        .arg("--registry")
        .arg(&path)
        .arg("list")
        .arg("--transport")
        .arg("bogus")
        .output()
        .expect("run cait list --transport bogus");
    assert_eq!(bad_transport.status.code(), Some(2));
}

#[test]
fn render_stdio_only() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_registry(&dir, "tools.toml", TWO_TOOLS_TOML);
    let sentinel = "SENTINEL_RENDER_SECRET_VALUE_7732";

    let compact = cait()
        .env("DOCS_API_KEY", sentinel)
        .env("DOCS_REGION", sentinel)
        .env("STATUS_TOKEN", sentinel)
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .output()
        .expect("run cait render");
    assert_eq!(compact.status.code(), Some(0));
    let out = stdout_str(&compact);
    let err = stderr_str(&compact);
    assert!(!out.contains(sentinel));
    assert!(!err.contains(sentinel));
    assert!(
        err.contains("cait: skipped status-endpoint (transport http is not stdio)"),
        "unexpected stderr: {err:?}"
    );
    assert_eq!(
        out.lines().count(),
        1,
        "default render output should be compact single-line JSON"
    );

    let parsed: Value = serde_json::from_str(&out).expect("valid render json");
    assert_eq!(
        parsed,
        serde_json::json!({
            "mcpServers": {
                "docs-mcp": {
                    "command": "docs-mcp-server",
                    "args": ["--root", "docs"]
                }
            },
            // Names only, and none for the server that was left out.
            "requires_env": {
                "docs-mcp": ["DOCS_API_KEY", "DOCS_REGION"]
            }
        })
    );

    let pretty = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .arg("--json")
        .output()
        .expect("run cait render --json");
    assert_eq!(pretty.status.code(), Some(0));
    let pretty_text = stdout_str(&pretty);
    assert!(
        pretty_text.lines().count() > 1,
        "--json render output should be pretty-printed"
    );
    let pretty_parsed: Value = serde_json::from_str(&pretty_text).expect("valid pretty json");
    assert_eq!(pretty_parsed, parsed);
    // Keys are sorted, and so are the names.
    let place = |text: &str| pretty_text.find(text).expect(text);
    assert!(place("\"args\"") < place("\"command\""));
    assert!(place("\"mcpServers\"") < place("\"requires_env\""));
    assert!(place("\"DOCS_API_KEY\"") < place("\"DOCS_REGION\""));
}

#[test]
fn render_id_filter_and_unknown() {
    let dir = TempDir::new().expect("tempdir");
    let path = write_registry(&dir, "tools.toml", TWO_TOOLS_TOML);

    let selected = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .arg("--id")
        .arg("docs-mcp")
        .output()
        .expect("run cait render --id docs-mcp");
    assert_eq!(selected.status.code(), Some(0));
    assert_eq!(stderr_str(&selected), "");
    let parsed: Value = serde_json::from_slice(&selected.stdout).expect("valid render json");
    assert_eq!(
        parsed["mcpServers"]
            .as_object()
            .expect("mcpServers object")
            .len(),
        1
    );
    assert!(parsed["mcpServers"].get("docs-mcp").is_some());

    let unknown = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .arg("--id")
        .arg("nope")
        .output()
        .expect("run cait render --id nope");
    assert_eq!(unknown.status.code(), Some(2));
    assert_eq!(stdout_str(&unknown), "");
    assert_eq!(stderr_str(&unknown), "cait: unknown tool id nope\n");
}

#[test]
fn render_empty_selection() {
    let dir = TempDir::new().expect("tempdir");
    let stdio_only = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
"#;
    let path = write_registry(&dir, "tools.toml", stdio_only);

    let plain = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .output()
        .expect("run cait render");
    assert_eq!(
        stdout_str(&plain),
        "{\"mcpServers\":{\"docs-mcp\":{\"command\":\"docs-mcp-server\",\"args\":[]}},\"requires_env\":{}}\n"
    );

    let out = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .arg("--kind")
        .arg("other")
        .output()
        .expect("run cait render --kind other");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        stdout_str(&out),
        "{\"mcpServers\":{},\"requires_env\":{}}\n"
    );
    assert_eq!(stderr_str(&out), "");

    let matched = cait()
        .arg("--registry")
        .arg(&path)
        .arg("render")
        .arg("--kind")
        .arg("mcp")
        .output()
        .expect("run cait render --kind mcp");
    assert_eq!(matched.status.code(), Some(0));
    assert_eq!(
        stdout_str(&matched),
        "{\"mcpServers\":{\"docs-mcp\":{\"command\":\"docs-mcp-server\",\"args\":[]}},\"requires_env\":{}}\n"
    );
    assert_eq!(stderr_str(&matched), "");
}
