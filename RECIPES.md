# arcopolis (Rust) — recipes

Runnable snippets mirroring `docs/RECIPES.md` in `duckdb-arcopolis`.

## 1. Stream an OAI-PMH v2.0 XML file with a record cap

```rust
use std::fs::File;
use std::io::BufReader;
use arcopolis::oai::OaiRecordReader;

let file = File::open("tests/data/oai_pmh_schemas.xml")?;
for rec in OaiRecordReader::new(BufReader::new(file)).with_max_records(10) {
    let rec = rec?;
    if !rec.deleted {
        println!("{} [{}] {:?}", rec.oai_identifier, rec.metadata_prefix.unwrap_or_default(), rec.title);
    }
}
```

## 2. Audit InvenioRDM JSONL or `hits.hits` API responses (all 12 tables)

```rust
use arcopolis::drift::audit_inveniordm_deposit;
use arcopolis::inveniordm::parse_inveniordm_str;
use arcopolis::manifests::parse_citation_cff;

let bundle = parse_inveniordm_str(&std::fs::read_to_string("tests/data/inveniordm_sample.json")?, None)?;
let cff = parse_citation_cff(&std::fs::read_to_string("tests/data/citation_cff_sample.cff")?)?;

for rec in &bundle.records {
    let matched = cff.iter().find(|c| c.doi.is_some() && c.doi == rec.concept_doi);
    let report = audit_inveniordm_deposit(rec, &bundle.creators, &bundle.rights, matched);
    println!("{report:#?}");
}
```

## 3. Parse Figshare, Dataverse, Dryad, and OSF JSON exports

```rust
use arcopolis::platforms::{parse_dataverse_str, parse_dryad_str, parse_figshare_str, parse_osf_str};

let fig = parse_figshare_str(&std::fs::read_to_string("tests/data/figshare_sample.json")?, None)?;
let dv = parse_dataverse_str(&std::fs::read_to_string("tests/data/dataverse_sample.json")?, None)?;
let dr = parse_dryad_str(&std::fs::read_to_string("tests/data/dryad_sample.json")?, None)?;
let osf = parse_osf_str(&std::fs::read_to_string("tests/data/osf_sample.json")?, None)?;
println!("fig={} dv_fields={} dryad={} osf={}", fig.articles.len(), dv.fields.len(), dr.datasets.len(), osf.nodes.len());
```

## 4. Check SPDX parity across local repo manifests

```rust
use arcopolis::drift::compare_manifest_licenses;
use arcopolis::manifests::{parse_citation_cff, parse_codemeta_json, parse_zenodo_json};

let cff = parse_citation_cff(&std::fs::read_to_string("tests/data/citation_cff_sample.cff")?)?;
let zj = parse_zenodo_json(&std::fs::read_to_string("tests/data/zenodo_json_sample.json")?)?;
let cm = parse_codemeta_json(&std::fs::read_to_string("tests/data/codemeta_sample.json")?)?;

let parity = compare_manifest_licenses(cff.first(), zj.first(), cm.first());
assert!(parity.all_consistent);
```

## 5. Run a dry-run InvenioRDM metadata update with a pluggable `HttpTransport`

```rust
use arcopolis::online::{HttpReply, HttpRequest, read_token_env, update_inveniordm_metadata};

// Plug in any HTTP client (ureq, reqwest::blocking, or a test closure):
let mut transport = |req: &HttpRequest| -> HttpReply {
    // Dispatch req.method / req.url / req.bearer_token / req.body
    let _ = req;
    HttpReply { status: 200, body: r#"{"id":"42","metadata":{"title":"Old"}}"#.into(), error: None }
};

let token = read_token_env(None).unwrap_or_default();
let dry_run = update_inveniordm_metadata(
    &mut transport,
    "https://sandbox.zenodo.org",
    "42",
    r#"{"copyright":"Copyright (c) 2026"}"#,
    &token,
    false, // dry-run by default
    false, // never auto-publish
);
println!("dry_run={} diff={}", dry_run.dry_run, dry_run.diff_summary);
```

## 6. Run the complete offline drift audit example

```sh
cargo run --example drift_audit
```
