# cait

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

Tools for the cai family: MCP and other tool connections, declared without secrets. This repository is the letter `t` (Tools — MCP and other connections) of family `cai` in `corbet-ai`; tools in the family ask for a bucket (kind and tier), never a model. This repository declares tool connections (which server, which transport, which environment variable names it needs) without ever holding a secret value, so harnesses can be handed a rendered MCP configuration.

Settings stay in the server repository's configs (`configs/ai.nix` in `corbet-infra/infra-corbet-ch`); the matching deployer is `corbet-nix/nixai`, which deploys a published release and never compiles.

## Build and checks

The crate is at the repository root. Its tests and lints, with the lock as committed:

    cargo fmt --all -- --check
    cargo test --locked --all-targets
    cargo clippy --locked --all-targets -- -D warnings

`.ci/ccid.toml` declares these checks; the generated files (`.ci/jobs.json`, `.forgejo/workflows/*`) are rendered with `ccid render` and never edited by hand.

## Tool registry

A tool-connection registry is one TOML file of `[[tools]]` entries, parsed
strictly (`deny_unknown_fields`) and validated by `cait::registry::Registry`.
Unknown fields anywhere, an empty registry and duplicate ids are errors.

| field | type | required | meaning |
|---|---|---|---|
| `id` | string | yes | lowercase `[a-z0-9][a-z0-9-]*`, unique in the registry |
| `kind` | string | yes | `mcp` or `other` (a plain command or endpoint) |
| `title` | string | no | human-readable title (default `""`) |
| `transport` | string | yes | `stdio`, `http` or `sse` |
| `command` | string | conditional | stdio only: a bare binary name or relative path (no absolute path, no `..`) |
| `args` | array | no | argv for the stdio command (no absolute paths, no `..`, no secret-shaped value) |
| `url` | string | conditional | http/sse only: `https://` or `http://`, no userinfo |
| `env` | array | no | NAMES of needed environment variables, `[A-Z][A-Z0-9_]*`, unique |
| `tools` | array | no | tool names the server offers, non-empty, unique |

`command` is required iff `transport = "stdio"` and must be absent otherwise;
`url` is required iff `transport` is `http` or `sse` and must be absent for
stdio.

**Never declare a secret value.** `env` names environment variables (for
example `EXAMPLE_API_KEY`); the value is supplied by the run environment and
is never written in the registry, read by this crate or printed. Any value
that looks like secret material is rejected with a kind-only error that never
echoes it.

`cait` declares connections only: it never spawns a tool, opens a connection
or speaks MCP (that is a later slice, if ever).

## Commands

Global option: `cait [--registry FILE] <command>`. `--registry` defaults to
`tools.toml` relative to the current directory. Every command loads and
validates the registry before running.

- `cait check [--json]` — validates the registry. Prints
  `ok: N tool connection(s)` on stdout when valid, or
  `{"ok":true,"count":N,"ids":[...]}` with sorted `ids` under `--json`.
- `cait list [--kind mcp|other] [--transport stdio|http|sse] [--json]` —
  lists declared connections sorted by id. Human output emits one
  tab-separated line per tool:
  `<id>\t<kind>\t<transport>\t<command-or-url>\t<env-names-comma-joined-or-empty>\t<declared-tools-count>`.
  `--json` emits an array of objects with `id`, `kind`, `transport`,
  `command`, `url`, `env`, and `tools` (`command`/`url` are `null` when not
  applicable). Environment values are never read or shown.
- `cait render [--kind mcp|other] [--id ID]... [--json]` — renders the
  selected stdio connections into an `mcpServers` JSON document on stdout:
  `{"mcpServers":{"<id>":{"command":"...","args":[...]}},"requires_env":{"<id>":["NAME"]}}`.
  Both default and `--json` modes write JSON to stdout; default is compact
  and `--json` is pretty-printed with sorted keys. Non-stdio (`http`/`sse`)
  selected tools are skipped with `cait: skipped <id> (transport <t> is not stdio)`
  on stderr. Empty selections emit `{"mcpServers":{},"requires_env":{}}` and exit `0`.

Render rule: no server entry has an `env`. Harnesses expand a reference to a
variable each in their own way, and some not at all, so `cait` names the
variables instead. `requires_env` maps each rendered server that needs any to
their names. Claude Code, opencode and Antigravity CLI (`agy`) pass their own
environment to a server, so whoever starts the harness sets each named variable
there, and refuses when one is not set, by name and never with a value. `cait`
reads no environment variable and holds no secret.

Codex is configured in TOML, does not read this document, and by its
documentation passes a server only the variables named in its `env_vars`.
Rendering that form is not built.

Exit codes:

| code | meaning |
|---|---|
| `0` | success (including empty `list`/`render` selections) |
| `1` | invalid registry content (`cait: <kind>: <id-or-"registry">` on stderr) |
| `2` | IO error, CLI usage error, or unknown `--id` (`cait: <kind>: <file name>` or `cait: unknown tool id <id>` on stderr) |

No command spawns a declared tool, opens a network connection, or reads any
environment variable.

## Browser tools

`browser/` holds two Chromium drivers over the DevTools protocol:
`browser/cdp-browser/cdp.mjs` starts a browser per run and kills it, and
`browser/agent-browser/` starts a browser with its own profile (over ssh,
or locally) and drives its tabs. See the README in each folder.

## Releases

`cait` has a release. It is built when it is dispatched, never on a commit: one static x86_64 Linux binary (`cait-v<version>-x86_64-unknown-linux-musl`), plus `SHA256SUMS` added by promotion. A release is tagged `cait-v<version>`, the version being the one in `Cargo.toml`. See `.ci/release.toml` and `.ci/cait-release-build.sh`.

## Licences

`cait` is LGPL-3.0-only with the LGPL-3.0 linking exception (`LICENSE`, `LICENSE.md`, `LICENSES/`).
