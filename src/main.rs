// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! cait: tools (MCP and other connections) for the cai family.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::{PossibleValuesParser, TypedValueParser as _};
use clap::{Parser, Subcommand};

use cait::cli;
use cait::registry::{ToolKind, Transport};

/// Tools for the cai family: MCP and other tool connections, declared without secrets.
#[derive(Parser)]
#[command(
    name = "cait",
    version,
    about = "Tools for the cai family: MCP and other tool connections, declared without secrets"
)]
struct Cli {
    /// Path to the tool-connection registry TOML file.
    #[arg(long, global = true, default_value = "tools.toml", value_name = "FILE")]
    registry: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a declared tool-connection registry.
    Check {
        /// Emit machine-readable JSON on stdout when valid.
        #[arg(long)]
        json: bool,
    },
    /// List declared tool connections sorted by id (env names only, never values).
    List {
        /// Filter by tool kind (mcp or other).
        #[arg(long, value_parser = kind_parser())]
        kind: Option<ToolKind>,
        /// Filter by transport (stdio, http, or sse).
        #[arg(long, value_parser = transport_parser())]
        transport: Option<Transport>,
        /// Emit machine-readable JSON array on stdout.
        #[arg(long)]
        json: bool,
    },
    /// Render selected stdio tool connections as an mcpServers JSON document.
    Render {
        /// Filter by tool kind (mcp or other).
        #[arg(long, value_parser = kind_parser())]
        kind: Option<ToolKind>,
        /// Select a specific tool id (may be repeated).
        #[arg(long, value_name = "ID")]
        id: Vec<String>,
        /// Pretty-print the JSON document with sorted keys (default is compact JSON).
        #[arg(long)]
        json: bool,
    },
}

fn kind_parser() -> impl clap::builder::TypedValueParser<Value = ToolKind> {
    PossibleValuesParser::new(["mcp", "other"]).map(|value| match value.as_str() {
        "mcp" => ToolKind::Mcp,
        "other" => ToolKind::Other,
        _ => unreachable!("validated by PossibleValuesParser"),
    })
}

fn transport_parser() -> impl clap::builder::TypedValueParser<Value = Transport> {
    PossibleValuesParser::new(["stdio", "http", "sse"]).map(|value| match value.as_str() {
        "stdio" => Transport::Stdio,
        "http" => Transport::Http,
        "sse" => Transport::Sse,
        _ => unreachable!("validated by PossibleValuesParser"),
    })
}

fn run() -> ExitCode {
    let args = Cli::parse();
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();

    match args.command {
        Command::Check { json } => cli::check(&args.registry, json, &mut stdout, &mut stderr),
        Command::List {
            kind,
            transport,
            json,
        } => cli::list(
            &args.registry,
            kind,
            transport,
            json,
            &mut stdout,
            &mut stderr,
        ),
        Command::Render { kind, id, json } => {
            cli::render(&args.registry, kind, &id, json, &mut stdout, &mut stderr)
        }
    }
}

fn main() -> ExitCode {
    run()
}
