//! Offline deposit-drift audit example mirroring `test/sql/drift_audit.sql`.
//!
//! Run from the repository root with: `cargo run --example drift_audit`

use std::fs;

use arcopolis::drift::{audit_inveniordm_deposit, compare_manifest_licenses};
use arcopolis::inveniordm::parse_inveniordm_str;
use arcopolis::manifests::{parse_citation_cff, parse_codemeta_json, parse_zenodo_json};
use arcopolis::oai::parse_oai_document_xml;

fn main() -> arcopolis::Result<()> {
    let root = format!("{}/tests/data", env!("CARGO_MANIFEST_DIR"));

    let inveniordm = parse_inveniordm_str(
        &fs::read_to_string(format!("{root}/inveniordm_sample.json"))?,
        None,
    )?;
    let cff = parse_citation_cff(&fs::read_to_string(format!(
        "{root}/citation_cff_sample.cff"
    ))?)?;
    let zenodo = parse_zenodo_json(&fs::read_to_string(format!(
        "{root}/zenodo_json_sample.json"
    ))?)?;
    let codemeta =
        parse_codemeta_json(&fs::read_to_string(format!("{root}/codemeta_sample.json"))?)?;

    println!("=== InvenioRDM drift audit ===");
    for rec in &inveniordm.records {
        let matched_cff = cff
            .iter()
            .find(|c| c.doi.is_some() && c.doi == rec.concept_doi);
        let drift =
            audit_inveniordm_deposit(rec, &inveniordm.creators, &inveniordm.rights, matched_cff);
        println!(
            "record={} title={:?} missing_orcid={} missing_copyright={} license_mismatch={}",
            drift.record_id,
            drift.title,
            drift.missing_primary_orcid,
            drift.missing_copyright,
            drift.license_mismatch,
        );
    }

    let parity = compare_manifest_licenses(cff.first(), zenodo.first(), codemeta.first());
    println!(
        "\n=== Manifest license parity ===\ncff={:?} zenodo={:?} codemeta={:?} consistent={}",
        parity.cff_spdx, parity.zenodo_spdx, parity.codemeta_spdx, parity.all_consistent
    );

    let oai = parse_oai_document_xml(&fs::read_to_string(format!("{root}/oai_pmh_sample.xml"))?)?;
    println!("\n=== OAI-PMH sample ({} records) ===", oai.len());
    for rec in &oai {
        println!(
            "id={} deleted={} prefix={:?} title={:?}",
            rec.oai_identifier, rec.deleted, rec.metadata_prefix, rec.title
        );
    }

    Ok(())
}
