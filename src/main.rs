// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! cait: tools (MCP and other connections) for the cai family.

use clap::Parser;

/// Tools for the cai family: MCP and other tool connections, declared without secrets.
#[derive(Parser)]
#[command(name = "cait", version, about)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
