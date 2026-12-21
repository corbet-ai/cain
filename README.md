# cain: Nodes

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

cain is the node registry of the cai family: `cain` is letter **n** (Nodes) of the signed cai order. A node is a declared execution node — a place where a run may land — described by its kind, its zone, its capacity and its health state. This crate holds those declarations as data; it probes no machine and contacts nothing.

Current state: declared-nodes registry (`model`, strict TOML `registry` loader, and `cain nodes` CLI).

## Where Nodes sits in the cai order

The signed letter table of the cai family runs: order → matching → orchestrator picks → slot reserved → run → usage and verdict. Nodes (n) is the registry that order consults when a run needs a place to land. Tools ask for a bucket — a kind and a tier — never for a model; the order resolves the bucket against the declared nodes.

## No-probing rule

Health is declared data (`declared`, `up`, `down`, or `draining`), written by whoever observes. Observation lives in `cai-o`; `cain` only reads declared TOML files under `--nodes` and never connects to, scans, or probes any machine.

## Node file shape

Each `*.toml` file in the nodes directory (default `nodes/`) declares one node. Unknown fields are rejected; an optional `notes` string is accepted and discarded so no free text ever enters memory or JSON output.

| Field | Type | Required | Description |
|---|---|---|---|
| `id` | string | yes | Unique lowercase identifier matching `[a-z0-9][a-z0-9-]*` |
| `kind` | string | yes | Order kind this node can serve (matches `p/kinds/` shape `[a-z0-9][a-z0-9-]*`) |
| `zone` | string | yes | Confidentiality zone: `public`, `private`, or `confidential` (the zone type of [`caiz`](https://git.corbet.ch/corbet-ai/caiz)) |
| `capacity` | integer | yes | Positive integer capacity units (`> 0`) |
| `health` | string | no | Declared health: `declared` (default), `up`, `down`, or `draining` |
| `notes` | string | no | Optional operator comment in TOML; ignored and never emitted |

See [nodes/example.toml](nodes/example.toml) for a commented fixture.

## Commands

Global flag: `--nodes DIR` (default `nodes`).

```sh
cain nodes list [--kind K] [--zone Z] [--health H] [--json]
cain nodes show ID [--json]
cain nodes check [--json]
cain --version
```

- `cain nodes list`: prints `id kind zone capacity health` one line per node sorted by `id`, or a JSON array with `--json`. Never lists an invalid registry.
- `cain nodes show ID`: prints the single declared node. When absent, exits `1` and writes `not found: ID` to stderr (or `{"error":"not-found","id":"..."}` to stderr with `--json`).
- `cain nodes check`: loads and validates all `*.toml` files in deterministic filename order. Exits `0` with `ok: N nodes` (or `{"ok":true,"count":N}`), or exits `1` with the first structured error on stderr (or `{"ok":false,"errors":[...]}` on stdout with `--json`).

## JSON contracts

- `nodes list --json`: JSON array of node objects `{"id":...,"kind":...,"zone":...,"capacity":...,"health":...}` in sorted `id` order; only declared fields are emitted.
- `nodes show ID --json`: single node object with the same five fields; on missing id, single stderr line `{"error":"not-found","id":"..."}` and exit `1`.
- `nodes check --json`: `{"ok":true,"count":N}` on exit `0`, or `{"ok":false,"errors":[{"kind":...,"file":...,"other_file":...,"field":...,"reason":...}]}` on exit `1`. Error records never echo file values or free text beyond the offending file and field name.

## Licence

LGPL-3.0-only WITH LGPL-3.0-linking-exception. See `LICENSE` and
`LICENSES/`.

## Build and check

```sh
cargo build --locked
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --all-targets --locked -- -D warnings
```

The binary answers `cain --version` with `cain <version>` and `cain --help` with usage.

## Not here

- No machine probing: nothing in this crate connects to, scans or measures a machine; health states are declarations, recorded as data.
- No placement or matching logic: matching stays in `cai-m` and the orchestrator.
- No daemon, no network: `cain` only reads declared files on demand.
- No secrets: no credentials, tokens or keys live in this repository.
- No deployment: deployment is `corbet-nix/nixai`; values stay in the server repository's configs. This crate declares nodes, it does not place or run anything on them.
