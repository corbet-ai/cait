// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! Command implementations for the `cait` CLI (`check`, `list`, `render`).
//!
//! All commands operate purely on the declared tool-connection registry:
//! they never spawn a declared tool, open a network connection, or read
//! any environment variable.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::registry::{Registry, Tool, ToolKind, Transport};

/// Exit code for a valid run.
pub const EXIT_OK: u8 = 0;

/// Exit code for invalid registry content.
pub const EXIT_INVALID: u8 = 1;

/// Exit code for IO errors, usage errors, or unknown `--id` arguments.
pub const EXIT_IO_OR_USAGE: u8 = 2;

#[derive(Serialize)]
struct CheckOutput<'a> {
    ok: bool,
    count: usize,
    ids: Vec<&'a str>,
}

#[derive(Serialize)]
struct ListEntry<'a> {
    id: &'a str,
    kind: &'static str,
    transport: &'static str,
    command: Option<&'a str>,
    url: Option<&'a str>,
    env: &'a [String],
    tools: &'a [String],
}

/// Rendered `mcpServers` document consumed by a harness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderDocument<'a> {
    /// Map from tool id to rendered stdio server entry.
    #[serde(rename = "mcpServers")]
    pub mcp_servers: BTreeMap<&'a str, RenderedServer<'a>>,
    /// The names of the environment variables each rendered server needs, by
    /// tool id; a server that needs none is not listed. Whoever starts the
    /// harness sets them, and refuses when one is not set.
    pub requires_env: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

/// One rendered stdio server entry under `mcpServers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RenderedServer<'a> {
    /// Declared command name or relative path.
    pub command: &'a str,
    /// Declared command arguments.
    pub args: &'a [String],
}

/// The CLI string name for a [`ToolKind`].
pub fn kind_str(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Mcp => "mcp",
        ToolKind::Other => "other",
    }
}

/// The CLI string name for a [`Transport`].
pub fn transport_str(transport: Transport) -> &'static str {
    match transport {
        Transport::Stdio => "stdio",
        Transport::Http => "http",
        Transport::Sse => "sse",
    }
}

/// Load and validate a registry, mapping errors to the CLI stderr format and exit code.
///
/// `Registry::load` returns `ToolError { kind: "parse", id: <file-name> }` only on
/// file read failures (exit 2); all parse/validation errors carry either an empty
/// id or a validated tool id (exit 1).
pub fn load_registry(path: &Path, stderr: &mut dyn Write) -> Result<Registry, ExitCode> {
    match Registry::load(path) {
        Ok(registry) => Ok(registry),
        Err(err) => {
            if err.kind == "parse" && !err.id.is_empty() {
                let _ = writeln!(stderr, "cait: {}: {}", err.kind, err.id);
                Err(ExitCode::from(EXIT_IO_OR_USAGE))
            } else {
                let target = if err.id.is_empty() {
                    "registry"
                } else {
                    err.id.as_str()
                };
                let _ = writeln!(stderr, "cait: {}: {}", err.kind, target);
                Err(ExitCode::from(EXIT_INVALID))
            }
        }
    }
}

/// Validate a registry and print either human summary or JSON status.
pub fn check(
    registry_path: &Path,
    json: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let registry = match load_registry(registry_path, stderr) {
        Ok(r) => r,
        Err(code) => return code,
    };

    if json {
        let out = CheckOutput {
            ok: true,
            count: registry.tools.len(),
            ids: registry.ids_sorted(),
        };
        let encoded = match serde_json::to_string(&out) {
            Ok(s) => s,
            Err(_) => {
                let _ = writeln!(stderr, "cait: render-error: registry");
                return ExitCode::from(EXIT_IO_OR_USAGE);
            }
        };
        if writeln!(stdout, "{encoded}").is_err() {
            return ExitCode::from(EXIT_IO_OR_USAGE);
        }
    } else if writeln!(stdout, "ok: {} tool connection(s)", registry.tools.len()).is_err() {
        return ExitCode::from(EXIT_IO_OR_USAGE);
    }

    ExitCode::from(EXIT_OK)
}

/// List declared tool connections sorted by id, optionally filtered by kind and transport.
pub fn list(
    registry_path: &Path,
    kind: Option<ToolKind>,
    transport: Option<Transport>,
    json: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let registry = match load_registry(registry_path, stderr) {
        Ok(r) => r,
        Err(code) => return code,
    };

    let mut tools: Vec<&Tool> = registry
        .tools
        .iter()
        .filter(|tool| kind.is_none_or(|wanted| tool.kind == wanted))
        .filter(|tool| transport.is_none_or(|wanted| tool.transport == wanted))
        .collect();
    tools.sort_by(|a, b| a.id.cmp(&b.id));

    if json {
        let entries: Vec<ListEntry<'_>> = tools
            .into_iter()
            .map(|tool| ListEntry {
                id: tool.id.as_str(),
                kind: kind_str(tool.kind),
                transport: transport_str(tool.transport),
                command: tool.command.as_deref(),
                url: tool.url.as_deref(),
                env: tool.needs_env(),
                tools: &tool.tools,
            })
            .collect();
        let encoded = match serde_json::to_string(&entries) {
            Ok(s) => s,
            Err(_) => {
                let _ = writeln!(stderr, "cait: render-error: registry");
                return ExitCode::from(EXIT_IO_OR_USAGE);
            }
        };
        if writeln!(stdout, "{encoded}").is_err() {
            return ExitCode::from(EXIT_IO_OR_USAGE);
        }
    } else {
        for tool in tools {
            let endpoint = match tool.transport {
                Transport::Stdio => tool.command.as_deref().unwrap_or(""),
                Transport::Http | Transport::Sse => tool.url.as_deref().unwrap_or(""),
            };
            let env_names = tool.needs_env().join(",");
            if writeln!(
                stdout,
                "{}\t{}\t{}\t{}\t{}\t{}",
                tool.id,
                kind_str(tool.kind),
                transport_str(tool.transport),
                endpoint,
                env_names,
                tool.tools.len()
            )
            .is_err()
            {
                return ExitCode::from(EXIT_IO_OR_USAGE);
            }
        }
    }

    ExitCode::from(EXIT_OK)
}

/// Build the `mcpServers` render document for the selected tools.
///
/// Unknown entries in `ids` emit `cait: unknown tool id <id>` to `stderr` and
/// return exit code 2. Non-stdio selected tools are skipped with a notice on
/// `stderr`.
pub fn build_render_document<'a>(
    registry: &'a Registry,
    kind: Option<ToolKind>,
    ids: &[String],
    stderr: &mut dyn Write,
) -> Result<RenderDocument<'a>, ExitCode> {
    for req_id in ids {
        if registry.by_id(req_id).is_none() {
            let _ = writeln!(stderr, "cait: unknown tool id {req_id}");
            return Err(ExitCode::from(EXIT_IO_OR_USAGE));
        }
    }

    let mut selected: Vec<&Tool> = registry
        .tools
        .iter()
        .filter(|tool| ids.is_empty() || ids.iter().any(|wanted| wanted == &tool.id))
        .filter(|tool| kind.is_none_or(|wanted| tool.kind == wanted))
        .collect();
    selected.sort_by(|a, b| a.id.cmp(&b.id));

    let mut mcp_servers: BTreeMap<&'a str, RenderedServer<'a>> = BTreeMap::new();
    let mut requires_env: BTreeMap<&'a str, BTreeSet<&'a str>> = BTreeMap::new();
    for tool in selected {
        match tool.transport {
            Transport::Stdio => {
                // No `env` entry: each harness reads one its own way, and a
                // server inherits the variables where none stands.
                let names: BTreeSet<&'a str> =
                    tool.needs_env().iter().map(String::as_str).collect();
                if !names.is_empty() {
                    requires_env.insert(tool.id.as_str(), names);
                }
                mcp_servers.insert(
                    tool.id.as_str(),
                    RenderedServer {
                        command: tool.command.as_deref().unwrap_or(""),
                        args: &tool.args,
                    },
                );
            }
            Transport::Http | Transport::Sse => {
                let _ = writeln!(
                    stderr,
                    "cait: skipped {} (transport {} is not stdio)",
                    tool.id,
                    transport_str(tool.transport)
                );
            }
        }
    }

    Ok(RenderDocument {
        mcp_servers,
        requires_env,
    })
}

/// Render selected stdio tools as an `mcpServers` JSON document on stdout.
///
/// Both modes write JSON to stdout: default is compact JSON; `json = true`
/// pretty-prints with sorted keys.
pub fn render(
    registry_path: &Path,
    kind: Option<ToolKind>,
    ids: &[String],
    json: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let registry = match load_registry(registry_path, stderr) {
        Ok(r) => r,
        Err(code) => return code,
    };

    let doc = match build_render_document(&registry, kind, ids, stderr) {
        Ok(d) => d,
        Err(code) => return code,
    };

    let encoded = if json {
        serde_json::to_value(&doc).and_then(|value| serde_json::to_string_pretty(&value))
    } else {
        serde_json::to_string(&doc)
    };
    let encoded = match encoded {
        Ok(s) => s,
        Err(_) => {
            let _ = writeln!(stderr, "cait: render-error: registry");
            return ExitCode::from(EXIT_IO_OR_USAGE);
        }
    };

    if writeln!(stdout, "{encoded}").is_err() {
        return ExitCode::from(EXIT_IO_OR_USAGE);
    }

    ExitCode::from(EXIT_OK)
}
