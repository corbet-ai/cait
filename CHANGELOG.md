# Changelog

## Unreleased

- Initial crate scaffold with CI and release declarations; no tool-connection capability yet.
- Tool-connection registry type with strict parsing and validation (library; CLI follows).
- `cait check`, `cait list`, and `cait render` CLI commands over declared tool-connection registries (env names only; never reads env values, spawns tools, or speaks MCP).
- `cait render` writes no `env` entry and names the variables each server needs in `requires_env`. A name written as its own value reached the server as that value.
