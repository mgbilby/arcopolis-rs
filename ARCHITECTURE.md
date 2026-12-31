# Architecture

`arcopolis` mirrors `duckdb-arcopolis`'s full 76-function scholarly repository
data model and transport-agnostic workflow layer in idiomatic, feature-gated
Rust with `#![forbid(unsafe_code)]`.

## Design principles

1. **Reuse mature codec and registry crates.** `quick-xml`, `serde_json`,
   `yaml-rust2`, and `spdx` handle XML, JSON, YAML 1.2, and canonical SPDX
   identifiers so `arcopolis` focuses exclusively on scholarly schemas,
   crosswalks, and deposit-drift/workflow semantics.
2. **Transport-agnostic, zero bundled HTTP/async stack.** No HTTP client, no
   async runtime, no SQLite, and no C/system dependencies. Offline parsers
   accept `&str` or `BufRead` streams; `online` workflows accept any caller-
   supplied `HttpTransport` (a closure or adapter around `ureq`, `reqwest`,
   `hyper`, or test mocks), keeping the crate `wasm32`-compatible.
3. **Cross-reference sibling crates & repos.** ORCID validation (`yorc`), ISNI
   validation (`isni`), MARCXML (`marcrs`), broad format conversion
   (`commonmeta`), and repository-host-specific release heuristics such as
   GitHub `"Full Changelog"` stub detection (`florere`) stay outside this crate.
4. **Safety bounds.**
   - XML nesting depth capped at `128`.
   - Single OAI-PMH `<record>` payload capped at `MAX_RECORD_BYTES` (`64 MiB`).
   - Single JSON object capped at `MAX_OBJECT_BYTES` (`64 MiB`).
   - `quick-xml` does not expand DTD/custom entities; only predefined XML
     entities and numeric character references are decoded in a single pass.
   - `online` enforces HTTPS on all non-loopback endpoints, redacts bearer
     tokens from error messages, defaults all mutating calls to dry-run
     (`apply = false`), gates publishing explicitly (`publish = false`), and
     discards newly unlocked edit drafts on failed writes.

## Module layout

- `src/error.rs` — `Error` (`Io`, `Xml`, `Json`, `Yaml`, `LimitExceeded`, `Security`, `Protocol`) and `Result<T>`.
- `src/oai.rs` (`oai`) — `OaiRecord`, `OaiIdentify`, `OaiSet`, `OaiMetadataFormat`, `OaiRecordReader<R: BufRead>`, `parse_oai_record_xml`, `parse_oai_document_xml`, `extract_oai_error`, `extract_oai_resumption_token`, `parse_oai_identify_xml`, `parse_oai_sets_xml`, `parse_oai_metadata_formats_xml`.
- `src/inveniordm.rs` (`inveniordm`) — all 12 normalized tables (`InvenioRecord`, `InvenioCreator`, `InvenioRight`, `InvenioRelated`, `InvenioFunding`, `InvenioFile`, `InvenioSubject`, `InvenioDate`, `InvenioCommunity`, `InvenioLocation`, `InvenioReference`, `InvenioIdentifier`), `InvenioBundle`, legacy Zenodo fallbacks, `parse_inveniordm_str`, `parse_inveniordm_reader`.
- `src/platforms.rs` (`platforms`) — normalized extractors and streaming parsers for Figshare v2/v3, Dataverse Native API (incl. lossless `DataverseField`), Dryad API v2, and OSF API v2 (JSON:API).
- `src/manifests.rs` (`manifests`) — `CitationCffRecord`, `ZenodoJsonRecord`, `CodemetaRecord`, `parse_citation_cff`, `parse_zenodo_json`, `parse_codemeta_json`.
- `src/audit.rs` (`audit`) — `normalize_spdx`, `is_valid_spdx_id`, `validate_spdx_expression`.
- `src/drift.rs` (`drift`) — `DepositDrift`, `ManifestLicenseParity`, `audit_inveniordm_deposit`, `compare_manifest_licenses`.
- `src/online.rs` (`online`) — `HttpTransport`, `HttpRequest`, `HttpReply`, `MutationResult`, `MergedMetadata`, OAI-PMH harvesting/verb workflows, InvenioRDM fetch/search/user-records, and dry-run-by-default metadata/draft/file/publish/version workflows.
