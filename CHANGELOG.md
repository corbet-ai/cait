# Changelog

## Unreleased

- Initial crate scaffold with CI and release declarations; no tool-connection capability yet.
- Tool-connection registry type with strict parsing and validation (library; CLI follows).
- `cait check`, `cait list`, and `cait render` CLI commands over declared tool-connection registries (env names and name-to-self render placeholders only; never reads env values, spawns tools, or speaks MCP).
