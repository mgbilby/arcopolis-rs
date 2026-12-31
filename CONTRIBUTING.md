# Contributing to `arcopolis-rs`

Bug reports and pull requests are welcome. Keep pull requests small, and add a
test for every change in behavior.

## Repository layout

| path | contents |
|---|---|
| `src/` | `arcopolis` library: `error`, `oai`, `inveniordm`, `platforms`, `manifests`, `audit`, `drift`, `online` |
| `examples/` | `drift_audit.rs` mirroring `duckdb-arcopolis/test/sql/drift_audit.sql` |
| `tests/` | `parity.rs` integration suite and `tests/data/` (all 13 shared synthetic fixtures) |
| `docs/PARITY.md` | 1:1 parity table against all 76 functions in `duckdb-arcopolis` v0.1.0 |
| `COMPARISON.md` | crates.io landscape matrix and `commonmeta` field comparison |
| `ARCHITECTURE.md` | design rules, reused crates, and safety bounds |

## Checks before a pull request

```sh
cargo fmt --check
cargo test --all-features --all-targets
cargo test --no-default-features
cargo test --no-default-features --features oai
cargo test --no-default-features --features inveniordm
cargo test --no-default-features --features manifests
cargo test --no-default-features --features platforms
cargo test --no-default-features --features audit
cargo test --no-default-features --features drift
cargo test --no-default-features --features online
cargo clippy --all-features --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps
cargo publish --dry-run
```

## Rules the code keeps

- **Reuse mature codecs and registries.** Do not hand-roll XML, JSON, YAML, or
  SPDX validators (`quick-xml`, `serde_json`, `yaml-rust2`, `spdx`).
- **Keep online workflows transport-agnostic.** Never add a concrete HTTP/TLS
  client or async runtime dependency; callers plug in `online::HttpTransport`.
- **No duplication with sibling crates or repos.** Keep ORCID validation in
  `yorc`, ISNI in `isni`, MARCXML in `marcrs`, broad format conversion in
  `commonmeta`, and GitHub-specific release heuristics (like
  `is_changelog_stub`) in `florere`.
- **Parity with `duckdb-arcopolis`.** Schema, platform, workflow, or audit
  changes update `docs/PARITY.md` and `tests/data/` in the same change set.
- **No `unsafe`, no panics on untrusted data.**

## Releases

Versions follow Semantic Versioning; every release has an entry in
[CHANGELOG.md](CHANGELOG.md) and a tag `v<version>`.

## Licence of contributions

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in `arcopolis-rs` by you shall be licensed as MIT,
without any additional terms or conditions.
