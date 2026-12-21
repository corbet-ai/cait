// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception
//! cait: tools (MCP and other connections) for the cai family.
//!
//! This crate declares tool connections — which server, which transport
//! and which environment variable names a connection needs — without
//! ever holding a secret value, so harnesses can be handed a rendered
//! MCP configuration. Tools ask for a bucket (kind and tier), never a
//! model.
//!
//! The [`registry`] module declares those connections: strict TOML
//! parsing and validation, with environment variable names only.

pub mod cli;
pub mod registry;

/// The name of this crate.
pub const CRATE_NAME: &str = "cait";
