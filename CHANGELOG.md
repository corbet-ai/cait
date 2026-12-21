# Changelog

## Unreleased

- Initial crate scaffold with CI and release declarations; no tool-connection capability yet.
- Tool-connection registry type with strict parsing and validation (library; CLI follows).
- `cait check`, `cait list`, and `cait render` CLI commands over declared tool-connection registries (env names and references to them only; never reads env values, spawns tools, or speaks MCP).
- `cait render` writes each `env` entry as `"NAME": "${NAME}"`. A bare name reached the server as the value.
