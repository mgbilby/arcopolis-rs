//! High-level offline deposit-drift and cross-manifest parity checks.
//!
//! Goes beyond raw parsing to give `florere` and offline audit CLIs typed,
//! structured findings matching `test/sql/drift_audit.sql` in
//! `duckdb-arcopolis`. Repository-host-specific heuristics (such as GitHub
//! `"Full Changelog"` stub detection) belong in `florere`, not `arcopolis`.

use serde::{Deserialize, Serialize};

use crate::audit::normalize_spdx;
use crate::inveniordm::{InvenioCreator, InvenioRecord, InvenioRight};
use crate::manifests::{CitationCffRecord, CodemetaRecord, ZenodoJsonRecord};

/// Structured deposit-drift report for one InvenioRDM record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositDrift {
    pub record_id: String,
    pub doi: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub missing_primary_orcid: bool,
    pub missing_copyright: bool,
    pub deposit_licenses: Vec<String>,
    pub cff_license_spdx: Option<String>,
    /// `true` when both deposit and `CITATION.cff` declare licenses and none match.
    pub license_mismatch: bool,
}

/// Evaluate drift checks on a single InvenioRDM record, optionally cross-checked
/// against a local `CITATION.cff` manifest.
pub fn audit_inveniordm_deposit(
    record: &InvenioRecord,
    creators: &[InvenioCreator],
    rights: &[InvenioRight],
    cff: Option<&CitationCffRecord>,
) -> DepositDrift {
    let primary_creator = creators
        .iter()
        .find(|c| c.record_id == record.record_id && c.role_kind == "creator" && c.ordinal == 0);
    let missing_primary_orcid = primary_creator.is_some_and(|c| c.orcid.is_none());
    let missing_copyright = record
        .copyright
        .as_deref()
        .is_none_or(|c| c.trim().is_empty());

    let deposit_licenses: Vec<String> = rights
        .iter()
        .filter(|rt| rt.record_id == record.record_id)
        .filter_map(|rt| {
            rt.license_id
                .as_deref()
                .and_then(normalize_spdx)
                .or_else(|| rt.title.as_deref().and_then(normalize_spdx))
        })
        .collect();

    let cff_license_spdx = cff
        .and_then(|c| c.license.as_deref())
        .and_then(normalize_spdx);
    let license_mismatch = match &cff_license_spdx {
        Some(expected) if !deposit_licenses.is_empty() => {
            !deposit_licenses.iter().any(|l| l == expected)
        }
        _ => false,
    };

    DepositDrift {
        record_id: record.record_id.clone(),
        doi: record.doi.clone(),
        title: record.title.clone(),
        version: record.version.clone(),
        missing_primary_orcid,
        missing_copyright,
        deposit_licenses,
        cff_license_spdx,
        license_mismatch,
    }
}

/// Cross-manifest SPDX license parity summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestLicenseParity {
    pub cff_spdx: Option<String>,
    pub zenodo_spdx: Option<String>,
    pub codemeta_spdx: Option<String>,
    pub all_consistent: bool,
}

/// Compare normalized SPDX license identifiers across local repo manifests.
pub fn compare_manifest_licenses(
    cff: Option<&CitationCffRecord>,
    zenodo: Option<&ZenodoJsonRecord>,
    codemeta: Option<&CodemetaRecord>,
) -> ManifestLicenseParity {
    let cff_spdx = cff
        .and_then(|c| c.license.as_deref())
        .and_then(normalize_spdx);
    let zenodo_spdx = zenodo
        .and_then(|z| z.license.as_deref())
        .and_then(normalize_spdx);
    let codemeta_spdx = codemeta
        .and_then(|m| m.license.as_deref())
        .and_then(normalize_spdx);

    let present: Vec<&str> = [
        cff_spdx.as_deref(),
        zenodo_spdx.as_deref(),
        codemeta_spdx.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();

    let all_consistent = present
        .first()
        .is_none_or(|first| present.iter().all(|other| other == first));

    ManifestLicenseParity {
        cff_spdx,
        zenodo_spdx,
        codemeta_spdx,
        all_consistent,
    }
}
