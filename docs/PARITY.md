# Parity with the DuckDB extension

`arcopolis` (`arcopolis-rs`) exists beside
[`duckdb-arcopolis`](https://github.com/mgbilby/duckdb-arcopolis), the DuckDB
Community Extension implementing scholarly repository harvesting protocols,
platform metadata schemas, deposit manifests, SPDX normalization, and
dry-run-by-default OAI-PMH / InvenioRDM workflows as SQL functions. The two are
separate implementations of the exact same data model — one in C++17 for DuckDB,
one in pure Rust as a library — and this page records 1:1 parity across all
**76 functions** of `duckdb-arcopolis` **v0.1.0**.

Every fixture under `tests/data/` (all 13 files) is copied directly from
`duckdb-arcopolis/test/data/` and exercised by both suites (`test/sql/*.test` +
`test/cpp/core_test.cpp` in C++, and `tests/parity.rs` in Rust).

## Function-by-function parity (all 76 functions)

### 1. OAI-PMH v2.0 XML (offline + online verbs)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `oai_records(path [, max_records := N])` | `oai::OaiRecordReader` (+ `with_max_records`) | implemented (`oai_dc`, `qdc`, `oai_datacite`, nested `cerif`, `mods`) |
| `oai_records_xml(xml_text)` | `oai::parse_oai_document_xml` / `oai::parse_oai_record_xml` | implemented |
| `oai_harvest(endpoint, ...)` | `online::harvest_oai_pages` | implemented (transport-agnostic `HttpTransport`, loop detection, `<error>` handling) |
| `oai_identify(endpoint)` | `online::fetch_oai_identify` / `oai::parse_oai_identify_xml` | implemented |
| `oai_sets(endpoint [, max_pages])` | `online::fetch_oai_sets` / `oai::parse_oai_sets_xml` | implemented |
| `oai_metadata_formats(endpoint [, identifier])` | `online::fetch_oai_metadata_formats` / `oai::parse_oai_metadata_formats_xml` | implemented |

### 2. InvenioRDM records JSON / JSONL (12 tables + lateral `*_json` twins = 24 functions)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `inveniordm_records` / `inveniordm_records_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.records` / `extract_record` | implemented (incl. legacy Zenodo `conceptrecid`/`conceptdoi`/`doi`) |
| `inveniordm_creators` / `inveniordm_creators_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.creators` / `extract_creators` | implemented (creators + contributors + legacy flat creators) |
| `inveniordm_rights` / `inveniordm_rights_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.rights` / `extract_rights` | implemented (incl. `is_custom` + legacy `metadata.license`) |
| `inveniordm_related` / `inveniordm_related_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.related` / `extract_related` | implemented (incl. explicit `scheme`) |
| `inveniordm_funding` / `inveniordm_funding_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.funding` / `extract_funding` | implemented (incl. multi-ID award fan-out) |
| `inveniordm_files` / `inveniordm_files_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.files` / `extract_files` | implemented (`file_order`, `is_default_preview`, legacy `files[]`) |
| `inveniordm_subjects` / `inveniordm_subjects_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.subjects` / `extract_subjects` | implemented |
| `inveniordm_dates` / `inveniordm_dates_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.dates` / `extract_dates` | implemented |
| `inveniordm_communities` / `inveniordm_communities_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.communities` / `extract_communities` | implemented |
| `inveniordm_locations` / `inveniordm_locations_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.locations` / `extract_locations` | implemented (GeoJSON `Point` coordinates) |
| `inveniordm_references` / `inveniordm_references_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.references` / `extract_references` | implemented |
| `inveniordm_identifiers` / `inveniordm_identifiers_json` | `inveniordm::parse_inveniordm_{reader,str}` → `.identifiers` / `extract_identifiers` | implemented |

### 3. Figshare, Dataverse, Dryad, and OSF (14 tables + lateral `*_json` twins = 28 functions)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `figshare_{articles,authors,files}` (+ `*_json`) | `platforms::parse_figshare_{reader,str}` / `extract_figshare_{article,authors,files}` | implemented |
| `dataverse_{datasets,authors,fields,files}` (+ `*_json`) | `platforms::parse_dataverse_{reader,str}` / `extract_dataverse_{dataset,authors,fields,files}` | implemented (incl. lossless `DataverseField`) |
| `dryad_{datasets,authors,related,funding}` (+ `*_json`) | `platforms::parse_dryad_{reader,str}` / `extract_dryad_{dataset,authors,related,funding}` | implemented (incl. HAL `_embedded`) |
| `osf_{nodes,contributors,files}` (+ `*_json`) | `platforms::parse_osf_{reader,str}` / `extract_osf_{node,contributors,files}` | implemented (JSON:API `data`/`included`/`embeds`) |

### 4. Repository citation & deposit manifests (6 functions)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `citation_cff` / `citation_cff_yaml` | `manifests::parse_citation_cff` (via `yaml-rust2`) | implemented (multi-doc `---`, indent-0 lists, block scalars, DOI fallback) |
| `zenodo_json` / `zenodo_json_text` | `manifests::parse_zenodo_json` | implemented |
| `codemeta_json` / `codemeta_json_text` | `manifests::parse_codemeta_json` | implemented (incl. `softwareVersion`, object `identifier`, `license.url`) |

### 5. InvenioRDM online query & dry-run-by-default writes (10 functions)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `inveniordm_fetch_record` | `online::fetch_inveniordm_record` | implemented |
| `inveniordm_search` | `online::search_inveniordm_records` | implemented (incl. `sort`, `all_versions`) |
| `inveniordm_user_records` | `online::search_inveniordm_user_records` | implemented |
| `inveniordm_update_metadata` | `online::update_inveniordm_metadata` | implemented (`pids` preserved, RFC 7396 `null` delete, 404-only unlock, rollback) |
| `inveniordm_create_draft` | `online::create_inveniordm_draft` | implemented |
| `inveniordm_upload_file` | `online::upload_inveniordm_file` | implemented (3-step init → content → commit + rollback) |
| `inveniordm_publish_draft` | `online::publish_inveniordm_draft` | implemented |
| `inveniordm_delete_draft` | `online::delete_inveniordm_draft` | implemented |
| `inveniordm_delete_file` | `online::delete_inveniordm_file` | implemented |
| `inveniordm_new_version` | `online::new_inveniordm_version` | implemented |

### 6. Scalars (2 functions)

| DuckDB extension (`duckdb-arcopolis` v0.1.0) | Rust crate (`arcopolis` v0.1.0) | status |
|---|---|---|
| `normalize_spdx(raw)` | `audit::normalize_spdx` | implemented (exact alias parity + full `spdx` crate registry) |
| `arcopolis_token_present([token_env])` | `online::token_env_present` | implemented |

## Rust-only additions (not in `duckdb-arcopolis`)

| capability | API | notes |
|---|---|---|
| Canonical SPDX ID validation | `audit::is_valid_spdx_id` | delegates directly to `spdx::license_id` |
| SPDX expression validation | `audit::validate_spdx_expression` | delegates directly to `spdx::Expression::parse` |
| Typed deposit-drift audit | `drift::audit_inveniordm_deposit` | returns `DepositDrift` struct mirroring `test/sql/drift_audit.sql` |
| Cross-manifest license parity | `drift::compare_manifest_licenses` | returns `ManifestLicenseParity` across CFF, `.zenodo.json`, CodeMeta |

## Engine-layer differences & intentional omissions

| capability | Rust status |
|---|---|
| `httpfs` / S3 / globs / `filename` / `file_index` / Zstd Parquet | out of scope: DuckDB's VFS and SQL layer (feed any `BufRead` into `arcopolis`) |
| `FileCompressionType::AUTO_DETECT` (`.gz`/`.zst`) | caller wraps `BufRead` (e.g. `flate2::read::GzDecoder`) |
| Concrete HTTP/TLS stack | intentionally pluggable via `online::HttpTransport` (no forced `reqwest`/`tokio`/`OpenSSL` dependency) |
| ORCID validation/normalization | out of scope: use `yorc` (`mgbilby/yorc-rs`) — matches `duckdb-arcopolis` deferring to `duckdb-yorc` |
| DOI/ROR/ISNI/VIAF scalars & bulk readers | out of scope: use `isni` / `commonmeta` (matches `duckdb-arcopolis` deferring to `duckdb-viaf`) |
| GitHub-specific changelog-stub detection (`is_changelog_stub`) | intentionally excluded from both `duckdb-arcopolis` and `arcopolis-rs`; lives in `florere` |

## Cross-check with the extension

Both implementations run the same audit query over the same 13 fixtures:

```sh
# Rust
cargo test --all-features --all-targets
cargo run --example drift_audit

# DuckDB extension
make core_test
./build/release/duckdb < test/sql/drift_audit.sql
```

## Working rule

Every change to schema fields, normalization rules, platform extractors, or
workflow semantics in `duckdb-arcopolis` updates `src/` here in the same change
set, and re-copies the fixtures under `tests/data/` from
`duckdb-arcopolis/test/data/`.
