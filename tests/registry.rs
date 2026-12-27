// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Integration tests for the tool-connection registry.
//!
//! Fixtures are hand-written TOML strings; any key-shaped test value is
//! assembled at run time from pieces (RULES.md), and fake hosts use
//! `.invalid` documentation names. No network, no real endpoints.

use cait::registry::{Registry, ToolKind, Transport};

fn err_kind(text: &str) -> &'static str {
    Registry::parse(text)
        .expect_err("registry should be rejected")
        .kind
}

#[test]
fn parses_valid_registry() {
    let text = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
title = "Documentation server"
transport = "stdio"
command = "docs-mcp-server"
args = ["--root", "docs"]
env = ["DOCS_API_KEY", "DOCS_REGION"]
tools = ["search", "fetch"]

[[tools]]
id = "status-endpoint"
kind = "other"
transport = "http"
url = "https://example.invalid/status"
"#;
    let registry = Registry::parse(text).expect("valid registry parses");
    registry.validate().expect("valid registry validates");

    let mcp = registry.by_id("docs-mcp").expect("docs-mcp is declared");
    assert_eq!(mcp.kind, ToolKind::Mcp);
    assert_eq!(mcp.transport, Transport::Stdio);
    assert_eq!(mcp.command.as_deref(), Some("docs-mcp-server"));
    assert_eq!(mcp.args, ["--root", "docs"]);
    assert_eq!(mcp.title, "Documentation server");
    assert_eq!(mcp.needs_env(), ["DOCS_API_KEY", "DOCS_REGION"]);
    assert_eq!(mcp.tools, ["search", "fetch"]);
    assert_eq!(mcp.url, None);

    let status = registry
        .by_id("status-endpoint")
        .expect("status-endpoint is declared");
    assert_eq!(status.kind, ToolKind::Other);
    assert_eq!(status.transport, Transport::Http);
    assert_eq!(
        status.url.as_deref(),
        Some("https://example.invalid/status")
    );
    assert_eq!(status.command, None);
    assert!(status.args.is_empty());
    assert!(status.needs_env().is_empty());

    assert_eq!(registry.ids_sorted(), ["docs-mcp", "status-endpoint"]);
    assert!(registry.by_id("absent").is_none());
}

#[test]
fn rejects_unknown_field() {
    let text = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
secrets = ["NOPE"]
"#;
    assert_eq!(err_kind(text), "unknown-field");
}

#[test]
fn rejects_duplicate_id() {
    let text = r#"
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
    assert_eq!(err_kind(text), "duplicate-id");
}

#[test]
fn rejects_bad_id() {
    let uppercase = r#"
[[tools]]
id = "Docs-MCP"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
"#;
    let leading_hyphen = r#"
[[tools]]
id = "-docs"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
"#;
    let empty = r#"
[[tools]]
id = ""
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
"#;
    assert_eq!(err_kind(uppercase), "bad-id");
    assert_eq!(err_kind(leading_hyphen), "bad-id");
    assert_eq!(err_kind(empty), "bad-id");
}

#[test]
fn rejects_bad_kind_and_transport() {
    let bad_kind = r#"
[[tools]]
id = "docs-mcp"
kind = "grpc"
transport = "stdio"
command = "docs-mcp-server"
"#;
    let bad_transport = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "carrier-pigeon"
command = "docs-mcp-server"
"#;
    // An unknown enum variant fails strict parsing.
    assert_eq!(err_kind(bad_kind), "parse");
    assert_eq!(err_kind(bad_transport), "parse");
}

#[test]
fn rejects_stdio_without_command() {
    let text = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
"#;
    assert_eq!(err_kind(text), "missing-command");
}

#[test]
fn rejects_http_with_command() {
    let text = r#"
[[tools]]
id = "status-endpoint"
kind = "other"
transport = "http"
command = "status"
url = "https://example.invalid/status"
"#;
    assert_eq!(err_kind(text), "unexpected-command");
}

#[test]
fn rejects_missing_url() {
    let text = r#"
[[tools]]
id = "status-endpoint"
kind = "other"
transport = "sse"
"#;
    assert_eq!(err_kind(text), "missing-url");
}

#[test]
fn rejects_stdio_with_url() {
    let text = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
url = "https://example.invalid/mcp"
"#;
    assert_eq!(err_kind(text), "unexpected-url");
}

#[test]
fn rejects_absolute_command_and_parent_args() {
    let absolute = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "/usr/bin/docs-mcp-server"
"#;
    let parent = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--root", "../outside"]
"#;
    assert_eq!(err_kind(absolute), "bad-command");
    assert_eq!(err_kind(parent), "bad-command");
}

#[test]
fn rejects_url_with_userinfo() {
    let text = r#"
[[tools]]
id = "status-endpoint"
kind = "other"
transport = "http"
url = "https://operator:pass@example.invalid/status"
"#;
    assert_eq!(err_kind(text), "bad-url");
}

#[test]
fn rejects_non_http_url() {
    let text = r#"
[[tools]]
id = "status-endpoint"
kind = "other"
transport = "http"
url = "ftp://example.invalid/status"
"#;
    assert_eq!(err_kind(text), "bad-url");
}

#[test]
fn rejects_bad_env_name() {
    let lowercase = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
env = ["docs_api_key"]
"#;
    let leading_digit = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
env = ["1DOCS_KEY"]
"#;
    assert_eq!(err_kind(lowercase), "bad-env-name");
    assert_eq!(err_kind(leading_digit), "bad-env-name");
}

#[test]
fn rejects_duplicate_env() {
    let text = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
env = ["DOCS_API_KEY", "DOCS_API_KEY"]
"#;
    assert_eq!(err_kind(text), "duplicate-env");
}

#[test]
fn rejects_secret_shaped_arg() {
    // Assembled from pieces on separate lines: never one literal on a line.
    let fake = ["sk-", "test", "0123456789abcdef"].concat();
    let text = format!(
        r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--token", "{fake}"]
"#
    );
    let err = Registry::parse(&text).expect_err("secret-shaped arg is rejected");
    assert_eq!(err.kind, "secret-shaped");
    let message = err.to_string();
    assert!(
        !message.contains(&fake),
        "the error message must not echo the value: {message:?}"
    );
}

#[test]
fn rejects_secret_shaped_env_value_in_title() {
    // A value pasted into a documentation field is still rejected.
    let fake = ["ghp", "_", "0123456789abcdefghij"].concat();
    let text = format!(
        r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
title = "{fake}"
transport = "stdio"
command = "docs-mcp-server"
"#
    );
    let err = Registry::parse(&text).expect_err("secret-shaped title is rejected");
    assert_eq!(err.kind, "secret-shaped");
    assert!(!err.to_string().contains(&fake));
}

#[test]
fn rejects_empty_registry() {
    assert_eq!(err_kind(""), "empty-registry");
    assert_eq!(err_kind("# no tools declared\n"), "empty-registry");
}

#[test]
fn rejects_secret_shaped_command() {
    let fake = ["sk-", "test", "0123456789abcdef"].concat();
    let text = format!(
        r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "{fake}"
"#
    );
    let err = Registry::parse(&text).expect_err("secret-shaped command is rejected");
    assert_eq!(err.kind, "secret-shaped");
    assert!(!err.to_string().contains(&fake));
}

#[test]
fn rejects_flag_value_absolute_and_parent_paths() {
    let absolute = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--root=/etc/passwd"]
"#;
    let parent = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--dir=../outside"]
"#;
    let benign = r#"
[[tools]]
id = "docs-mcp"
kind = "mcp"
transport = "stdio"
command = "docs-mcp-server"
args = ["--root=docs/sub", "--format=json"]
"#;
    assert_eq!(err_kind(absolute), "bad-command");
    assert_eq!(err_kind(parent), "bad-command");
    assert!(Registry::parse(benign).is_ok());
}
