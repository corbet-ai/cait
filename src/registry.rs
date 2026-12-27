// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Tool-connection registry: which external tools exist, how they are
//! reached and which environment variables they need by name.
//!
//! No-secret rule: this module holds declarations only. An `env` entry
//! names an environment variable; a connection never carries a value,
//! and no repository file ever holds one. The registry declares a
//! connection — it never spawns a tool, opens a socket or speaks MCP.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The no-secret contract, stated once for callers and tests.
pub const CONTRACT: &str = "never a secret value";

/// One declared external tool connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    /// Tool identifier: unique in the registry.
    pub id: String,
    /// What the connection is: an MCP server or another connection.
    pub kind: ToolKind,
    /// Human-readable title.
    #[serde(default)]
    pub title: String,
    /// How the tool is reached.
    pub transport: Transport,
    /// The stdio binary: a bare name or relative path, required iff stdio.
    #[serde(default)]
    pub command: Option<String>,
    /// argv for the stdio command.
    #[serde(default)]
    pub args: Vec<String>,
    /// The endpoint, required iff http or sse.
    #[serde(default)]
    pub url: Option<String>,
    /// Names of the environment variables the tool needs; never values.
    #[serde(default)]
    pub env: Vec<String>,
    /// Tool names the server offers.
    #[serde(default)]
    pub tools: Vec<String>,
}

/// The kind of connection a tool declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolKind {
    /// An MCP server.
    Mcp,
    /// Another connection: a plain command or endpoint a harness invokes.
    Other,
}

/// The transport a tool is reached by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    /// A local command spoken to over stdin/stdout.
    Stdio,
    /// An HTTP endpoint.
    Http,
    /// A Server-Sent Events endpoint.
    Sse,
}

/// A registry of tool connections, loaded from a TOML file (`[[tools]]`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    /// The declared tools.
    #[serde(default)]
    pub tools: Vec<Tool>,
}

/// Structured validation/parsing error: a kind string and, only when the
/// tool id itself is valid, that id. Never the offending value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolError {
    /// One of the documented kind strings.
    pub kind: &'static str,
    /// The tool id when it is valid; empty otherwise.
    pub id: String,
}

impl ToolError {
    fn new(kind: &'static str, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.id.is_empty() {
            write!(f, "{}", self.kind)
        } else {
            write!(f, "{}: {}", self.kind, self.id)
        }
    }
}

impl std::error::Error for ToolError {}

impl Tool {
    /// The declared environment variable names this tool needs. Never values.
    pub fn needs_env(&self) -> &[String] {
        &self.env
    }

    fn validate(&self) -> Result<(), ToolError> {
        // Reject secret-shaped values first, before any error path that
        // could echo the id.
        reject_secret(&self.id, Shape::Strict).map_err(|_| ToolError::new("secret-shaped", ""))?;
        validate_id(&self.id)?;
        let id = self.id.as_str();
        reject_secret(&self.title, Shape::Strict)
            .map_err(|_| ToolError::new("secret-shaped", id))?;
        for name in &self.env {
            reject_secret(name, Shape::Strict).map_err(|_| ToolError::new("secret-shaped", id))?;
        }
        for name in &self.tools {
            reject_secret(name, Shape::Token).map_err(|_| ToolError::new("secret-shaped", id))?;
        }
        for arg in &self.args {
            reject_secret(arg, Shape::Token).map_err(|_| ToolError::new("secret-shaped", id))?;
        }
        if let Some(command) = &self.command {
            reject_secret(command, Shape::Token)
                .map_err(|_| ToolError::new("secret-shaped", id))?;
        }
        match self.transport {
            Transport::Stdio => {
                let Some(command) = &self.command else {
                    return Err(ToolError::new("missing-command", id));
                };
                validate_stdio(&self.args, command)?;
                if self.url.is_some() {
                    return Err(ToolError::new("unexpected-url", id));
                }
            }
            Transport::Http | Transport::Sse => {
                if self.command.is_some() {
                    return Err(ToolError::new("unexpected-command", id));
                }
                let Some(url) = &self.url else {
                    return Err(ToolError::new("missing-url", id));
                };
                validate_url(url, id)?;
            }
        }
        validate_env_names(&self.env, id)?;
        validate_tool_names(&self.tools, id)?;
        Ok(())
    }
}

impl Registry {
    /// Parse a registry from TOML. Strict: unknown fields are rejected.
    pub fn parse(text: &str) -> Result<Registry, ToolError> {
        let registry: Registry =
            toml::from_str(text).map_err(|e| ToolError::new(toml_error_kind(e.message()), ""))?;
        registry.validate()?;
        Ok(registry)
    }

    /// Load a registry from a TOML file. A read failure names only the
    /// file name, never its content.
    pub fn load(path: &Path) -> Result<Registry, ToolError> {
        let text = std::fs::read_to_string(path).map_err(|_| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("registry");
            ToolError::new("parse", name)
        })?;
        Self::parse(&text)
    }

    /// Validate every tool and reject duplicate ids.
    pub fn validate(&self) -> Result<(), ToolError> {
        if self.tools.is_empty() {
            return Err(ToolError::new("empty-registry", ""));
        }
        let mut ids: Vec<&str> = Vec::with_capacity(self.tools.len());
        for tool in &self.tools {
            tool.validate()?;
            if ids.contains(&tool.id.as_str()) {
                return Err(ToolError::new("duplicate-id", tool.id.as_str()));
            }
            ids.push(&tool.id);
        }
        Ok(())
    }

    /// The tool with this id, if declared.
    pub fn by_id(&self, id: &str) -> Option<&Tool> {
        self.tools.iter().find(|tool| tool.id == id)
    }

    /// Every declared id, sorted.
    pub fn ids_sorted(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.tools.iter().map(|tool| tool.id.as_str()).collect();
        ids.sort_unstable();
        ids
    }
}

fn validate_id(id: &str) -> Result<(), ToolError> {
    let bad = || ToolError::new("bad-id", "");
    if id.is_empty() {
        return Err(bad());
    }
    let mut chars = id.chars();
    let Some(first) = chars.next() else {
        return Err(bad());
    };
    if !is_lower_alnum(first) {
        return Err(bad());
    }
    if !chars.all(|c| is_lower_alnum(c) || c == '-') {
        return Err(bad());
    }
    Ok(())
}

fn is_lower_alnum(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn validate_stdio(args: &[String], command: &str) -> Result<(), ToolError> {
    if command.is_empty() {
        return Err(ToolError::new("missing-command", ""));
    }
    // A bare binary name or relative path: no absolute path, no parent.
    check_relative(command)?;
    for arg in args {
        check_relative(arg)?;
    }
    Ok(())
}

/// Reject an absolute path or a `..` path component.
fn check_relative(value: &str) -> Result<(), ToolError> {
    if value.starts_with('/') {
        return Err(ToolError::new("bad-command", ""));
    }
    if Path::new(value)
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(ToolError::new("bad-command", ""));
    }
    if let Some((_, rhs)) = value.split_once('=') {
        check_relative(rhs)?;
    }
    Ok(())
}

fn validate_url(url: &str, id: &str) -> Result<(), ToolError> {
    if url.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(ToolError::new("bad-url", id));
    }
    // Credentials never travel in a declaration: reject userinfo.
    let after_scheme = url.split_once("://").map(|(_, rest)| rest).unwrap_or("");
    let authority = after_scheme.split('/').next().unwrap_or("");
    if authority.contains('@') {
        return Err(ToolError::new("bad-url", id));
    }
    reject_secret(url, Shape::Strict).map_err(|_| ToolError::new("secret-shaped", id))?;
    Ok(())
}

fn validate_env_names(env: &[String], id: &str) -> Result<(), ToolError> {
    let mut seen: Vec<&str> = Vec::with_capacity(env.len());
    for name in env {
        if !is_env_name(name) {
            return Err(ToolError::new("bad-env-name", id));
        }
        if seen.contains(&name.as_str()) {
            return Err(ToolError::new("duplicate-env", id));
        }
        seen.push(name);
    }
    Ok(())
}

fn is_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_uppercase()
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn validate_tool_names(tools: &[String], id: &str) -> Result<(), ToolError> {
    let mut seen: Vec<&str> = Vec::with_capacity(tools.len());
    for name in tools {
        if name.is_empty() {
            return Err(ToolError::new("bad-tool-name", id));
        }
        if seen.contains(&name.as_str()) {
            return Err(ToolError::new("duplicate-tool", id));
        }
        seen.push(name);
    }
    Ok(())
}

/// Which fields get the long-token heuristic on top of the fixed needles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Needles only.
    Strict,
    /// Needles, or a long `[A-Za-z0-9+/=_-]` token.
    Token,
}

/// Whether a value looks like secret material.
fn reject_secret(value: &str, shape: Shape) -> Result<(), ()> {
    // Built from pieces so no key-shaped literal sits on a source line.
    let needles: [String; 6] = [
        ["sk", "-"].concat(),
        ["-----", "BEGIN"].concat(),
        ["ghp", "_"].concat(),
        ["AKI", "A"].concat(),
        ["xoxb", "-"].concat(),
        ["Bear", "er "].concat(),
    ];
    if needles.iter().any(|needle| value.contains(needle.as_str())) {
        return Err(());
    }
    if shape == Shape::Token && has_long_token(value) {
        return Err(());
    }
    Ok(())
}

fn has_long_token(value: &str) -> bool {
    let mut run: usize = 0;
    for c in value.chars() {
        if is_token_char(c) {
            run += 1;
            if run >= 32 {
                return true;
            }
        } else {
            run = 0;
        }
    }
    false
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '_' | '-')
}

fn toml_error_kind(message: &str) -> &'static str {
    let lower = message.to_ascii_lowercase();
    if lower.contains("unknown field") {
        "unknown-field"
    } else {
        "parse"
    }
}
