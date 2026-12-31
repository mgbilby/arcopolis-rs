# Changelog

All notable changes to `arcopolis-rs` are recorded here.

## 0.1.0

Initial release with full 1:1 parity against `duckdb-arcopolis` v0.1.0 (76
functions across 13 shared synthetic fixtures):

- **`oai`:** streaming `OaiRecordReader` (`BufRead`, `max_records`) +
  `parse_oai_record_xml` / `parse_oai_document_xml` built on `quick-xml 0.43`,
  normalizing `oai_dc`, `qdc`, `oai_datacite`, OpenAIRE `cerif` (incl. nested
  entity wrappers), and `mods`, plus `extract_oai_error`,
  `extract_oai_resumption_token`, and `Identify` / `ListSets` /
  `ListMetadataFormats` XML parsers.
- **`inveniordm`:** lossless reader on `serde_json` covering all 12 normalized
  tables (`records`, `creators`+`contributors`, `rights`, `related`, `funding`
  with multi-ID award fan-out, `files`, `subjects`, `dates`, `communities`,
  `locations`, `references`, `identifiers`) across JSONL, arrays, single
  objects, `hits.hits` envelopes, and legacy Zenodo Deposition API fallbacks.
- **`platforms`:** normalized readers and extractors for Figshare v2/v3,
  Dataverse Native API (incl. lossless `DataverseField`), Dryad API v2 (HAL
  `_embedded`), and OSF API v2 (JSON:API `data`/`included`/`embeds`).
- **`manifests`:** `CITATION.cff` v1.2 (via `yaml-rust2 0.13`, incl. indent-0
  lists and block scalars), legacy `.zenodo.json`, and `codemeta.json` v2/v3
  JSON-LD (incl. `softwareVersion`, object `identifier`, and `license.url`).
- **`audit`:** `normalize_spdx` (expanded alias table + full `spdx 0.13`
  registry), `is_valid_spdx_id`, and `validate_spdx_expression`. GitHub-specific
  changelog-stub detection is intentionally excluded (belongs in `florere`).
- **`drift`:** `DepositDrift` and `ManifestLicenseParity` evaluators mirroring
  `duckdb-arcopolis/test/sql/drift_audit.sql`.
- **`online`:** transport-agnostic (`HttpTransport`) OAI-PMH harvesting and
  verb queries (`harvest_oai_pages`, `fetch_oai_{identify,sets,metadata_formats}`),
  InvenioRDM query workflows (`fetch_inveniordm_record`,
  `search_inveniordm_{records,user_records}`), and dry-run-by-default
  authenticated write workflows (`update_inveniordm_metadata` with `pids`
  preservation, RFC 7396 `null` deletion, 404-only unlock, and rollback;
  `create_inveniordm_draft`; 3-step `upload_inveniordm_file`;
  `publish_inveniordm_draft`; `delete_inveniordm_{draft,file}`;
  `new_inveniordm_version`; plus `token_env_present` / `read_token_env`).
- **Docs & CI:** `README.md`, `docs/PARITY.md`, `COMPARISON.md`,
  `ARCHITECTURE.md`, `RECIPES.md`, `WALKTHROUGH.md`, `CONTRIBUTING.md`,
  `SECURITY.md`, `CITATION.cff`, `NOTICE`, `.github/FUNDING.yml`, and
  `.github/workflows/ci.yml`.
