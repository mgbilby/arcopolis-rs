# Walkthrough

Run the bundled drift-audit example against the synthetic fixtures copied from
`duckdb-arcopolis/test/data/` (all 13 fixtures are exercised by `cargo test`):

```sh
cargo run --example drift_audit
```

Expected output:

```text
=== InvenioRDM drift audit ===
record=25806930 title=Some("mgbilby/REFINErs: REFINErs v0.2.0") missing_orcid=true missing_copyright=true license_mismatch=false
record=90000001 title=Some("example/complete-repo: v1.0.0") missing_orcid=false missing_copyright=false license_mismatch=false

=== Manifest license parity ===
cff=Some("BSD-3-Clause") zenodo=Some("BSD-3-Clause") codemeta=Some("BSD-3-Clause") consistent=true

=== OAI-PMH sample (2 records) ===
id=oai:zenodo.org:25806930 deleted=false prefix=Some("oai_dc") title=Some("mgbilby/REFINErs: REFINErs v0.2.0")
id=oai:zenodo.org:99999999 deleted=true prefix=None title=None
```

This matches the three queries in `duckdb-arcopolis/test/sql/drift_audit.sql`:

1. Record `25806930` flags `missing_orcid` and `missing_copyright`; record
   `90000001` passes cleanly.
2. `CITATION.cff`, `.zenodo.json`, and `codemeta.json` all normalize to
   `BSD-3-Clause`.
3. Tombstone record `oai:zenodo.org:99999999` is preserved with `deleted=true`;
   active record `oai:zenodo.org:25806930` normalizes its `oai_dc` payload.
