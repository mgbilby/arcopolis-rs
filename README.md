# arcopolis-rs

<!-- Add Zenodo Concept DOI badge once minted:
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.<CONCEPT_ID>.svg)](https://doi.org/10.5281/zenodo.<CONCEPT_ID>)
-->
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/arcopolis.svg)](https://crates.io/crates/arcopolis)
[![docs.rs](https://img.shields.io/docsrs/arcopolis)](https://docs.rs/arcopolis)
[![CI](https://github.com/mgbilby/arcopolis-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/mgbilby/arcopolis-rs/actions/workflows/ci.yml)
[![Rust 1.87+](https://img.shields.io/badge/rust-1.87%2B-orange.svg)](#minimum-supported-rust-version)

Scholarly repository and deposit metadata crosswalk for Rust — the companion
crate in full parity with
[`duckdb-arcopolis`](https://github.com/mgbilby/duckdb-arcopolis).

- **Reuses mature codecs, zero duplication.** Built directly on `quick-xml`
  (XML), `serde_json` (JSON/JSONL), `yaml-rust2` (YAML 1.2), and `spdx`
  (canonical SPDX registry and expression parser).
- **Fills the exact gaps on crates.io.** Streaming OAI-PMH v2.0 XML payload
  normalization (`oai_dc`, `qdc`, `oai_datacite`, OpenAIRE `cerif` incl. nested
  wrappers, `mods`) + `Identify`/`ListSets`/`ListMetadataFormats` verb parsers,
  lossless InvenioRDM metadata across all 12 normalized tables (with legacy
  Zenodo fallbacks and multi-ID awards), Figshare v2/v3, Dataverse Native API
  (incl. lossless `DataverseField`), Dryad API v2, OSF API v2 (JSON:API),
  repository manifests (`CITATION.cff`, `.zenodo.json`, `codemeta.json`),
  SPDX normalization, typed deposit-drift audits, and transport-agnostic
  OAI-PMH / InvenioRDM query & dry-run-by-default write workflows.
- **No DuckDB, no async runtime, no bundled HTTP client, no SQLite, no C deps.**
  `#![forbid(unsafe_code)]`, feature-gated, and pure Rust for `wasm32`.
- **Full parity with `duckdb-arcopolis` v0.1.0 (76 functions).** Tested against
  all 13 shared synthetic fixtures in `tests/data/`; see
  [docs/PARITY.md](docs/PARITY.md).

## Modules and feature flags

Every feature is opt-in with `--no-default-features`:

| feature | deps | exports |
|---|---|---|
| `oai` *(default)* | `quick-xml` | `OaiRecord`, `OaiIdentify`, `OaiSet`, `OaiMetadataFormat`, `OaiRecordReader`, `parse_oai_record_xml`, `parse_oai_document_xml`, `extract_oai_error`, `extract_oai_resumption_token`, `parse_oai_identify_xml`, `parse_oai_sets_xml`, `parse_oai_metadata_formats_xml` |
| `inveniordm` *(default)* | `serde`, `serde_json` | `InvenioBundle`, `InvenioRecord`, `InvenioCreator`, `InvenioRight`, `InvenioRelated`, `InvenioFunding`, `InvenioFile`, `InvenioSubject`, `InvenioDate`, `InvenioCommunity`, `InvenioLocation`, `InvenioReference`, `InvenioIdentifier`, `parse_inveniordm_str`, `parse_inveniordm_reader` |
| `manifests` *(default)* | `serde`, `serde_json`, `yaml-rust2` | `CitationCffRecord`, `ZenodoJsonRecord`, `CodemetaRecord`, `parse_citation_cff`, `parse_zenodo_json`, `parse_codemeta_json` |
| `platforms` *(default)* | `serde`, `serde_json` | Figshare (`Figshare{Article,Author,File,Bundle}`), Dataverse (`Dataverse{Dataset,Author,Field,File,Bundle}`), Dryad (`Dryad{Dataset,Author,Related,Funding,Bundle}`), OSF (`Osf{Node,Contributor,File,Bundle}`) + `parse_*_str` / `parse_*_reader` |
| `audit` *(default)* | `spdx` | `normalize_spdx`, `is_valid_spdx_id`, `validate_spdx_expression` |
| `drift` *(default)* | `inveniordm`, `manifests`, `audit` | `DepositDrift`, `ManifestLicenseParity`, `audit_inveniordm_deposit`, `compare_manifest_licenses` |
| `online` *(default)* | `oai`, `inveniordm` | Transport-agnostic `HttpTransport`, `HttpRequest`, `HttpReply`, `MutationResult`, `harvest_oai_pages`, `fetch_oai_{identify,sets,metadata_formats}`, `fetch_inveniordm_record`, `search_inveniordm_{records,user_records}`, `update_inveniordm_metadata`, `create_inveniordm_draft`, `upload_inveniordm_file`, `publish_inveniordm_draft`, `delete_inveniordm_{draft,file}`, `new_inveniordm_version`, `token_env_present` |

## Quick start

```toml
[dependencies]
arcopolis = "0.1"
```

```rust
use arcopolis::drift::audit_inveniordm_deposit;
use arcopolis::inveniordm::parse_inveniordm_str;
use arcopolis::manifests::parse_citation_cff;
use arcopolis::oai::parse_oai_document_xml;
use arcopolis::platforms::parse_dataverse_str;

let oai_xml = std::fs::read_to_string("tests/data/oai_pmh_sample.xml")?;
let oai = parse_oai_document_xml(&oai_xml)?;
assert_eq!(oai.len(), 2);

let inveniordm = std::fs::read_to_string("tests/data/inveniordm_sample.json")?;
let bundle = parse_inveniordm_str(&inveniordm, None)?;
let cff_yaml = std::fs::read_to_string("tests/data/citation_cff_sample.cff")?;
let cff = parse_citation_cff(&cff_yaml)?;

let drift = audit_inveniordm_deposit(
    &bundle.records[0],
    &bundle.creators,
    &bundle.rights,
    cff.first(),
);
assert!(drift.missing_copyright && drift.missing_primary_orcid);

let dv = parse_dataverse_str(&std::fs::read_to_string("tests/data/dataverse_sample.json")?, None)?;
assert_eq!(dv.datasets[0].identifier.as_deref(), Some("FK2/ABCDEF"));
```

Run the test suite and walkthrough example locally:

```sh
cargo test --all-targets
cargo run --example drift_audit
```

## Sibling crates (not duplicated)

- **[`yorc`](https://crates.io/crates/yorc)** ([`mgbilby/yorc-rs`](https://github.com/mgbilby/yorc-rs)) — ORCID v3.0 schema, XML/JSON, Public Data File streaming, and ISO 7064 `orcid_normalize`/`orcid_valid`.
- **[`isni`](https://crates.io/crates/isni)** — ISNI validation.
- **[`marcrs`](https://crates.io/crates/marcrs)** ([`mgbilby/marcrs`](https://github.com/mgbilby/marcrs)) — pure-Rust MARC 21 / MARCXML.
- **[`oai-pmh`](https://crates.io/crates/oai-pmh)** — live HTTP OAI-PMH v2.0 client (feed its raw `<metadata>` strings into `arcopolis::oai`).
- **[`commonmeta`](https://crates.io/crates/commonmeta)** — broad scholarly format conversion (Crossref, DataCite, OpenAlex, BibTeX, RIS, CSL) and live InvenioRDM pushes.
- **[`zenodo-rs`](https://crates.io/crates/zenodo-rs)** / **[`figshare-rs`](https://crates.io/crates/figshare-rs)** / **[`datahugger`](https://crates.io/crates/datahugger)** — async REST deposit/download clients.
- **`florere`** — repository-host-specific release heuristics (e.g., GitHub `"Full Changelog"` stub detection) and authenticated multi-repository sync orchestration.

## Documentation

| document | contents |
|---|---|
| [docs/PARITY.md](docs/PARITY.md) | 1:1 parity table against all 76 functions in `duckdb-arcopolis` v0.1.0 |
| [COMPARISON.md](COMPARISON.md) | crates.io matrix vs `commonmeta`, `oai-pmh`, `oai-pmh-rs`, `citeworks-cff`, `spdx`, `open-arrow-access-service`, `zenodo-rs`, `yorc`, `isni`, `marcrs` |
| [ARCHITECTURE.md](ARCHITECTURE.md) | design principles, reused crates, safety limits, and module layout |
| [RECIPES.md](RECIPES.md) | runnable Rust usage recipes mirroring `duckdb-arcopolis/docs/RECIPES.md` |
| [WALKTHROUGH.md](WALKTHROUGH.md) | guided run of `examples/drift_audit.rs` on the shared fixtures |
| [CONTRIBUTING.md](CONTRIBUTING.md), [CHANGELOG.md](CHANGELOG.md) | checks, conventions, release notes |
| [SECURITY.md](SECURITY.md), [NOTICE](NOTICE) | untrusted-input protections, transport security policy, non-affiliation statement, fixture provenance |

## Minimum supported Rust version

**Rust 1.87** (Edition 2024), matching [`mgbilby/yorc-rs`](https://github.com/mgbilby/yorc-rs) and [`mgbilby/marcrs`](https://github.com/mgbilby/marcrs).

## Security

Documents are treated as untrusted input with explicit nesting and size caps
(no DTD/entity expansion, zero bundled network stack). Transport-agnostic
`online` workflows enforce HTTPS for remote endpoints (plaintext `http://`
loopback only), redact bearer tokens from errors, default all mutations to
dry-run (`apply = false`), and discard newly unlocked drafts on failed writes.
See [SECURITY.md](SECURITY.md).

## License

MIT — see [LICENSE](LICENSE). The synthetic fixtures under `tests/data/` are
copied from `duckdb-arcopolis/test/data/`; see [NOTICE](NOTICE). This crate is
independent and not affiliated with, endorsed by, or sponsored by CERN/Zenodo,
InvenioRDM, OAI, DataCite, OpenAIRE, Library of Congress, Figshare, Dataverse,
Dryad, OSF, Citation File Format, CodeMeta, SPDX, or GitHub.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in `arcopolis-rs` by you shall be licensed as MIT,
without any additional terms or conditions.
