# `arcopolis-rs` vs. existing crates on crates.io

Snapshot measured from crates.io on **`2026-12-30`**. `arcopolis` fills the
lossless, dependency-light scholarly repository metadata & workflow gap —
**reusing** mature codec and registry crates (`quick-xml`, `serde_json`,
`yaml-rust2`, `spdx`) rather than duplicating them, keeping online workflows
**transport-agnostic** (zero bundled HTTP/TLS/async stack), and
**cross-referencing** sibling scholarly crates (`yorc`, `isni`, `marcrs`,
`oai-pmh`, `commonmeta`, `zenodo-rs`, `figshare-rs`, `datahugger`).

## Overview

| crate | version | downloads (2026-12-30) | last release | licence | MSRV | network/async | OAI-PMH XML | InvenioRDM | Figshare / Dataverse / Dryad / OSF | manifests | SPDX | workflows |
|---|---|---:|---|---|---|---|---|---|---|---|---|---|
| **`arcopolis`** | 0.1.0 | — | 2026-12-31 | MIT | 1.87 | **transport-agnostic (zero HTTP/async)** | **5 schemas + verbs** | **lossless (12 tables + legacy)** | **all 4 (14 tables)** | CFF / `.zenodo.json` / CodeMeta | **alias + `spdx`** | **OAI + dry-run InvenioRDM** |
| `commonmeta` | 0.14.1 | 6,362 | 2026-12-11 | MIT | — | `reqwest`+`tokio` (plus `--no-network`) | — | read+write (drops `copyright`/`isni`) | — | CFF / CodeMeta | bundled JSON | live push |
| `oai-pmh` | 0.7.0 | 316 | 2026-11-15 | MIT OR Apache-2.0 | — | `reqwest`+`tokio` | client only (unparsed payloads) | — | — | — | — | live OAI |
| `oai-pmh-rs` | 0.3.0 | 2,562 | 2026-12-18 | Apache-2.0 | 1.80 | optional Actix | **server** engine | — | — | — | — | server |
| `citeworks-cff` | 0.1.1 | 6,435 | 2022-08-31 | Apache-2.0 | 1.59 | no | — | — | — | CFF serde | — | — |
| `open-arrow-access-service` | 0.23.1 | 3,025 | 2026-12-27 | MIT | — | HTTP/S3 | live headers (DOAB/OAPEN/arXiv) | file attachments only | — | — | — | fetch |
| `spdx` | 0.13.8 | 33,639,222 | 2026-12-07 | Apache-2.0 | 1.85 | no (`no_std`) | — | — | — | — | ID + expr validator | — |
| `zenodo-rs` | 0.4.0 | 3,537 | 2026-11-23 | MIT | 1.86 | `reqwest`+`tokio` | — | Zenodo REST client | — | — | — | live REST |
| `figshare-rs` | 0.1.1 | 51 | 2026-04-22 | MIT | 1.86 | `reqwest`+`tokio` | — | — | Figshare REST | — | — | live REST |
| `datahugger` | 0.6.11 | 675 | 2026-12-08 | MIT OR Apache-2.0 | — | HTTP | — | dataset fetcher | downloaders | — | — | download |
| `yorc` | 0.1.0 | 62 | 2026-10-19 | MIT | 1.87 | optional blocking | — | — | — | — | — | ORCID |
| `isni` | 0.2.0 | 1,961 | 2026-12-05 | EUPL-1.2 | 1.87 | no | — | — | — | — | — | ISNI |
| `marcrs` | 0.1.1 | 63 | 2026-12-21 | MIT | 1.87 | no | envelopes (MARCXML) | — | — | — | — | MARC21 |

## Feature comparison

| feature | `commonmeta` 0.14.1 | `oai-pmh` 0.7.0 | `citeworks-cff` 0.1.1 | `spdx` 0.13.8 | `arcopolis` 0.1.0 |
|---|:--:|:--:|:--:|:--:|:--:|
| Zero bundled HTTP client / zero async runtime (`wasm32`-ready) | — (`--no-network` CLI) | — | ✅ | ✅ | ✅ |
| Streaming OAI-PMH v2.0 `<record>` reader + verbs (`Identify`, `ListSets`, `ListMetadataFormats`) | — | live HTTP | — | — | ✅ |
| OAI-PMH payload normalization (`oai_dc`, `qdc`, `oai_datacite`, nested `cerif`, `mods`) | — | raw string | — | — | ✅ |
| OAI-PMH deleted tombstones + `raw_metadata_xml` + `<error>` handling | — | envelope | — | — | ✅ |
| InvenioRDM: `metadata.copyright`, `rights[]` + `is_custom`, `creators`+`contributors` (`isni`/`gnd`/ROR) | partial | — | — | — | ✅ |
| InvenioRDM: `funding[]` (multi-ID awards), `file_order`/`is_default_preview`, `access`, `subjects`, `dates`, `communities`, GeoJSON `locations`, `references`, `identifiers`, legacy Zenodo fallbacks | partial | — | — | — | ✅ |
| Figshare v2/v3, Dataverse (lossless `DataverseField`), Dryad v2, OSF v2 (JSON:API) | — | — | — | — | ✅ |
| `CITATION.cff` v1.2, legacy `.zenodo.json`, `codemeta.json` v2/v3 JSON-LD | partial | — | CFF only | — | ✅ |
| SPDX prose/slug/CC-URL normalization + canonical SPDX ID/expression validation | partial | — | — | ID/expr only | ✅ *(reuses `spdx`)* |
| Structured `DepositDrift` & manifest license parity reports | — | — | — | — | ✅ |
| Transport-agnostic OAI harvest & dry-run-by-default InvenioRDM edit/upload/publish/delete/version workflows | live only | live OAI | — | — | ✅ *(pluggable `HttpTransport`)* |
| Crossref / DataCite / OpenAlex / BibTeX / RIS / CSL conversion | ✅ | — | — | — | out of scope *(use `commonmeta`)* |
| GitHub-specific `"Full Changelog"` release-note heuristics | — | — | — | — | out of scope *(lives in `florere`)* |

## Field coverage notes on `commonmeta` 0.14.1

Inspected directly in `front-matter/commonmeta-rs` (`src/formats/inveniordm.rs`
and `src/spdx.rs`):

- `commonmeta` **does** read and write InvenioRDM records, including
  `contributors`, `funding`, `rights`, legacy Zenodo `license` fallback,
  `files`, `custom_fields`, and ROR/ORCID normalization, and bundles the
  upstream SPDX `licenses.json` vocabulary (`src/spdx.rs`).
- `commonmeta` **does not** extract `metadata.copyright` or creator `isni`
  identifiers, does not expose normalized child tables for `file_order`,
  `communities`, GeoJSON `locations`, or Figshare/Dataverse/Dryad/OSF, and does
  not parse OAI-PMH v2.0 XML (`oai_dc`, `qdc`, `oai_datacite`, `cerif`, `mods`).
- `commonmeta`'s primary repository is `codeberg.org/front-matter/commonmeta-rs`
  (the crates.io release `0.14.1` is ahead of the GitHub mirror's `Cargo.toml`).

## Name availability on crates.io

- **`arcopolis`** is unused on crates.io (`0` matches on `2026-12-31`).
- **`acropolis`** is already taken (`0.3.2`, unrelated local AI model desktop app).
