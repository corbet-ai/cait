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

## Releases

`cait` has a release. It is built when it is dispatched, never on a commit: one static x86_64 Linux binary (`cait-v<version>-x86_64-unknown-linux-musl`), plus `SHA256SUMS` added by promotion. A release is tagged `cait-v<version>`, the version being the one in `Cargo.toml`. See `.ci/release.toml` and `.ci/cait-release-build.sh`.

## Licences

`cait` is LGPL-3.0-only with the LGPL-3.0 linking exception (`LICENSE`, `LICENSE.md`, `LICENSES/`).
