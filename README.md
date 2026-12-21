# cain: Nodes

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

cain is the node registry of the cai family: `cain` is letter **n** (Nodes) of the signed cai order. A node is a declared execution node — a place where a run may land — described by its kind, its zone, its capacity and its health state. This crate holds those declarations as data; it probes no machine and contacts nothing.

Current state: scaffold. The declared-nodes registry lands next.

## Where Nodes sits in the cai order

The signed letter table of the cai family runs: order → matching → orchestrator picks → slot reserved → run → usage and verdict. Nodes (n) is the registry that order consults when a run needs a place to land. Tools ask for a bucket — a kind and a tier — never for a model; the order resolves the bucket against the declared nodes.

## Licence

LGPL-3.0-only WITH LGPL-3.0-linking-exception.

## Build and check

```
cargo build --locked
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --all-targets --locked -- -D warnings
```

The binary answers `cain --version` with `cain <version>` and `cain --help` with usage.

## Not here

- No machine probing: nothing in this crate connects to, scans or measures a machine; health states are declarations, recorded as data.
- No secrets: no credentials, tokens or keys live in this repository.
- No deployment: deployment is `corbet-nix/nixai`; values stay in the server repository's configs. This crate declares nodes, it does not place or run anything on them.
