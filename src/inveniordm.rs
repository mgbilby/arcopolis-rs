//! Lossless offline InvenioRDM records JSON/JSONL parser across all 12
//! normalized tables.
//!
//! Built on [`serde_json`], preserving fields that legacy deposit APIs and
//! conversion-oriented crates (`commonmeta`) drop or flatten away:
//!
//! - `metadata.copyright`
//! - `metadata.rights[]` (multi-license SPDX + custom licenses with `is_custom`)
//! - `metadata.creators[]` AND `metadata.contributors[]` with raw `orcid`,
//!   `isni`, `gnd`, and `affiliation_rors` (validate ORCID via `yorc` and ISNI
//!   via `isni`!)
//! - `metadata.funding[]` with funder ROR, award number/title, and multi-ID
//!   award identifiers
//! - `metadata.related_identifiers[]` with explicit `scheme`
//! - `files.order`, `files.default_preview`, checksum, and byte size
//! - `metadata.subjects[]`, `metadata.dates[]`, `parent.communities`,
//!   GeoJSON `metadata.locations.features[]`, `metadata.references[]`, and
//!   alternate `metadata.identifiers[]`
//! - `access.record`, `access.files`, and raw `custom_fields` JSON
//! - Legacy Zenodo Deposition API fallbacks (`conceptrecid`, `conceptdoi`,
//!   flat `doi`, flat `creators[]`, `metadata.license`, `files[]` array)
//!
//! Accepts JSONL/NDJSON, single JSON objects, JSON arrays, and
//! `{"hits":{"hits":[...]}}` API search envelopes.

use std::collections::BTreeSet;
use std::io::BufRead;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result};

/// Maximum single JSON record size accepted by [`parse_inveniordm_reader`] (64 MiB).
pub const MAX_OBJECT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioRecord {
    pub record_id: String,
    pub concept_id: Option<String>,
    pub doi: Option<String>,
    pub concept_doi: Option<String>,
    pub resource_type: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub publication_date: Option<String>,
    pub description_html: Option<String>,
    pub copyright: Option<String>,
    pub access_record: Option<String>,
    pub access_files: Option<String>,
    pub custom_fields: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioCreator {
    pub record_id: String,
    /// `"creator"` or `"contributor"`.
    pub role_kind: String,
    /// `None` for creators; `role.id` for contributors.
    pub contributor_type: Option<String>,
    pub ordinal: i32,
    pub name: Option<String>,
    /// Raw trimmed ORCID identifier (validate/normalize via `yorc`).
    pub orcid: Option<String>,
    /// Raw trimmed ISNI identifier (validate/normalize via `isni`).
    pub isni: Option<String>,
    pub gnd: Option<String>,
    pub affiliation_names: Vec<String>,
    /// Raw trimmed ROR affiliation IDs.
    pub affiliation_rors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioRight {
    pub record_id: String,
    pub license_id: Option<String>,
    pub title: Option<String>,
    pub link: Option<String>,
    pub is_custom: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioRelated {
    pub record_id: String,
    pub identifier: Option<String>,
    pub scheme: Option<String>,
    pub relation_type: Option<String>,
    pub resource_type: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioFunding {
    pub record_id: String,
    pub funder_name: Option<String>,
    pub funder_ror: Option<String>,
    pub award_number: Option<String>,
    pub award_title: Option<String>,
    pub award_identifier: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioFile {
    pub record_id: String,
    pub filename: String,
    pub checksum: Option<String>,
    pub size_bytes: Option<i64>,
    pub file_order: i32,
    pub is_default_preview: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioSubject {
    pub record_id: String,
    pub subject: Option<String>,
    pub id: Option<String>,
    pub scheme: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioDate {
    pub record_id: String,
    pub date_value: Option<String>,
    pub date_type: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioCommunity {
    pub record_id: String,
    pub community_id: String,
    pub slug: Option<String>,
    pub title: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InvenioLocation {
    pub record_id: String,
    pub place: Option<String>,
    pub description: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioReference {
    pub record_id: String,
    pub ordinal: i32,
    pub reference: Option<String>,
    pub identifier: Option<String>,
    pub scheme: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvenioIdentifier {
    pub record_id: String,
    pub identifier: Option<String>,
    pub scheme: Option<String>,
}

/// All 12 normalized tables extracted from one or more InvenioRDM records.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InvenioBundle {
    pub records: Vec<InvenioRecord>,
    pub creators: Vec<InvenioCreator>,
    pub rights: Vec<InvenioRight>,
    pub related: Vec<InvenioRelated>,
    pub funding: Vec<InvenioFunding>,
    pub files: Vec<InvenioFile>,
    pub subjects: Vec<InvenioSubject>,
    pub dates: Vec<InvenioDate>,
    pub communities: Vec<InvenioCommunity>,
    pub locations: Vec<InvenioLocation>,
    pub references: Vec<InvenioReference>,
    pub identifiers: Vec<InvenioIdentifier>,
}

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn get_string(obj: &Value, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(Value::String(s)) => non_empty(Some(s)),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn id_or_string(val: Option<&Value>) -> Option<String> {
    match val {
        Some(Value::String(s)) => non_empty(Some(s)),
        Some(Value::Object(_)) => val.and_then(|v| get_string(v, "id")),
        _ => None,
    }
}

fn localized_string(val: Option<&Value>) -> Option<String> {
    match val {
        Some(Value::String(s)) => non_empty(Some(s)),
        Some(Value::Object(map)) => {
            if let Some(en) = map.get("en").and_then(Value::as_str)
                && let Some(clean) = non_empty(Some(en))
            {
                return Some(clean);
            }
            map.values()
                .filter_map(Value::as_str)
                .find_map(|s| non_empty(Some(s)))
        }
        _ => None,
    }
}

/// Expand a parsed JSON value into record objects (single object, JSON array,
/// or `{"hits":{"hits":[...]}}` search envelope).
pub fn unwrap_inveniordm_records(root: &Value) -> Vec<&Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().filter(|v| v.is_object()).collect();
    }
    if !root.is_object() {
        return Vec::new();
    }
    if let Some(hits) = root
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(Value::as_array)
    {
        return hits.iter().filter(|v| v.is_object()).collect();
    }
    vec![root]
}

/// Extract the top-level [`InvenioRecord`] row from a single record JSON object.
pub fn extract_record(obj: &Value) -> InvenioRecord {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let parent = obj.get("parent");
    let concept_id = parent
        .and_then(|p| get_string(p, "id"))
        .or_else(|| get_string(obj, "conceptrecid"));
    let concept_doi = parent
        .and_then(|p| p.get("pids"))
        .and_then(|p| p.get("doi"))
        .and_then(|d| get_string(d, "identifier"))
        .or_else(|| get_string(obj, "conceptdoi"));
    let doi = obj
        .get("pids")
        .and_then(|p| p.get("doi"))
        .and_then(|d| get_string(d, "identifier"))
        .or_else(|| get_string(obj, "doi"));
    let access_record = obj.get("access").and_then(|a| get_string(a, "record"));
    let access_files = obj.get("access").and_then(|a| get_string(a, "files"));
    let custom_fields = obj
        .get("custom_fields")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::to_string(v).ok());

    let meta = obj.get("metadata");
    let resource_type = meta.and_then(|m| id_or_string(m.get("resource_type")));
    let title = meta.and_then(|m| get_string(m, "title"));
    let version = meta.and_then(|m| get_string(m, "version"));
    let publication_date = meta.and_then(|m| get_string(m, "publication_date"));
    let description_html = meta.and_then(|m| get_string(m, "description"));
    let copyright = meta.and_then(|m| get_string(m, "copyright"));

    let mut source_url = None;
    if let Some(rel) = meta
        .and_then(|m| m.get("related_identifiers"))
        .and_then(Value::as_array)
    {
        let mut first_url = None;
        for item in rel {
            let scheme = get_string(item, "scheme")
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let ident = get_string(item, "identifier");
            let reltype = id_or_string(item.get("relation_type"))
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if scheme == "url"
                && let Some(url) = ident
            {
                if url.contains("github.com/")
                    && (reltype == "issupplementto" || reltype == "isderivedfrom")
                {
                    source_url = Some(url);
                    break;
                }
                if first_url.is_none() {
                    first_url = Some(url);
                }
            }
        }
        if source_url.is_none() {
            source_url = first_url;
        }
    }

    InvenioRecord {
        record_id,
        concept_id,
        doi,
        concept_doi,
        resource_type,
        title,
        version,
        publication_date,
        description_html,
        copyright,
        access_record,
        access_files,
        custom_fields,
        source_url,
    }
}

fn extract_person_list(
    record_id: &str,
    arr: Option<&Value>,
    role_kind: &str,
    out: &mut Vec<InvenioCreator>,
) {
    let Some(items) = arr.and_then(Value::as_array) else {
        return;
    };
    for (idx, item) in items.iter().enumerate() {
        if !item.is_object() {
            continue;
        }
        let contributor_type = if role_kind == "contributor" {
            id_or_string(item.get("role"))
        } else {
            None
        };
        let name;
        let mut orcid = None;
        let mut isni = None;
        let mut gnd = None;
        if let Some(po) = item.get("person_or_org") {
            name = get_string(po, "name").or_else(|| {
                let given = get_string(po, "given_name");
                let family = get_string(po, "family_name");
                match (family, given) {
                    (Some(f), Some(g)) => Some(format!("{f}, {g}")),
                    (Some(f), None) => Some(f),
                    (None, Some(g)) => Some(g),
                    (None, None) => None,
                }
            });
            if let Some(ids) = po.get("identifiers").and_then(Value::as_array) {
                for id_obj in ids {
                    let scheme = get_string(id_obj, "scheme")
                        .map(|s| s.to_ascii_lowercase())
                        .unwrap_or_default();
                    let Some(val) = get_string(id_obj, "identifier") else {
                        continue;
                    };
                    match scheme.as_str() {
                        "orcid" if orcid.is_none() => orcid = Some(val),
                        "isni" if isni.is_none() => isni = Some(val),
                        "gnd" if gnd.is_none() => gnd = Some(val),
                        _ => {}
                    }
                }
            }
        } else {
            // Legacy Zenodo deposition creator fallback
            name = get_string(item, "name");
            orcid = get_string(item, "orcid");
            gnd = get_string(item, "gnd");
        }
        let mut affiliation_names = Vec::new();
        let mut affiliation_rors = Vec::new();
        if let Some(affs) = item.get("affiliations").and_then(Value::as_array) {
            for aff in affs {
                if let Some(n) = get_string(aff, "name") {
                    affiliation_names.push(n);
                }
                if let Some(id) = get_string(aff, "id") {
                    affiliation_rors.push(id);
                }
            }
        } else if let Some(legacy_aff) = get_string(item, "affiliation") {
            affiliation_names.push(legacy_aff);
        }
        out.push(InvenioCreator {
            record_id: record_id.to_owned(),
            role_kind: role_kind.to_owned(),
            contributor_type,
            ordinal: i32::try_from(idx).unwrap_or(i32::MAX),
            name,
            orcid,
            isni,
            gnd,
            affiliation_names,
            affiliation_rors,
        });
    }
}

/// Extract creators and contributors from one record JSON object.
pub fn extract_creators(obj: &Value, out: &mut Vec<InvenioCreator>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    if let Some(meta) = obj.get("metadata") {
        extract_person_list(&record_id, meta.get("creators"), "creator", out);
        extract_person_list(&record_id, meta.get("contributors"), "contributor", out);
    }
}

/// Extract `metadata.rights[]` (or legacy `metadata.license`) rows from one record JSON object.
pub fn extract_rights(obj: &Value, out: &mut Vec<InvenioRight>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(meta) = obj.get("metadata") else {
        return;
    };
    if let Some(rights) = meta.get("rights").and_then(Value::as_array) {
        for item in rights {
            if !item.is_object() {
                continue;
            }
            let license_id = get_string(item, "id");
            let is_custom = license_id.is_none();
            out.push(InvenioRight {
                record_id: record_id.clone(),
                license_id,
                title: localized_string(item.get("title")),
                link: get_string(item, "link"),
                is_custom,
            });
        }
        return;
    }
    // Legacy Zenodo metadata.license fallback
    if let Some(lic) = meta.get("license")
        && let Some(license_id) = id_or_string(Some(lic))
    {
        out.push(InvenioRight {
            record_id,
            license_id: Some(license_id),
            title: None,
            link: None,
            is_custom: false,
        });
    }
}

/// Extract `metadata.related_identifiers[]` rows from one record JSON object.
pub fn extract_related(obj: &Value, out: &mut Vec<InvenioRelated>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(rel) = obj
        .get("metadata")
        .and_then(|m| m.get("related_identifiers"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in rel {
        if !item.is_object() {
            continue;
        }
        out.push(InvenioRelated {
            record_id: record_id.clone(),
            identifier: get_string(item, "identifier"),
            scheme: get_string(item, "scheme"),
            relation_type: id_or_string(item.get("relation_type")),
            resource_type: id_or_string(item.get("resource_type")),
        });
    }
}

/// Extract `metadata.funding[]` rows from one record JSON object.
///
/// Emits one row per award identifier when an award carries multiple entries in
/// `award.identifiers[]` (matching `duckdb-arcopolis`).
pub fn extract_funding(obj: &Value, out: &mut Vec<InvenioFunding>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(funding) = obj
        .get("metadata")
        .and_then(|m| m.get("funding"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in funding {
        if !item.is_object() {
            continue;
        }
        let funder = item.get("funder");
        let award = item.get("award");
        let mut award_identifier = None;
        let mut extra_ids = Vec::new();
        if let Some(aids) = award
            .and_then(|a| a.get("identifiers"))
            .and_then(Value::as_array)
        {
            for aid_obj in aids {
                if let Some(id_str) = get_string(aid_obj, "identifier") {
                    if award_identifier.is_none() {
                        award_identifier = Some(id_str);
                    } else {
                        extra_ids.push(id_str);
                    }
                }
            }
        }
        let base = InvenioFunding {
            record_id: record_id.clone(),
            funder_name: funder.and_then(|f| get_string(f, "name")),
            funder_ror: funder.and_then(|f| get_string(f, "id")),
            award_number: award.and_then(|a| get_string(a, "number")),
            award_title: award.and_then(|a| localized_string(a.get("title"))),
            award_identifier,
        };
        out.push(base.clone());
        for eid in extra_ids {
            let mut extra = base.clone();
            extra.award_identifier = Some(eid);
            out.push(extra);
        }
    }
}

/// Extract `files` rows preserving `files.order` and `files.default_preview`
/// (with legacy Zenodo `files[]` array fallback).
pub fn extract_files(obj: &Value, out: &mut Vec<InvenioFile>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(files) = obj.get("files") else {
        return;
    };
    if let Some(arr) = files.as_array() {
        let mut order: i32 = 0;
        for item in arr {
            if !item.is_object() {
                continue;
            }
            let filename = get_string(item, "filename")
                .or_else(|| get_string(item, "key"))
                .unwrap_or_default();
            let size_bytes = item
                .get("filesize")
                .or_else(|| item.get("size"))
                .and_then(Value::as_i64);
            out.push(InvenioFile {
                record_id: record_id.clone(),
                filename,
                checksum: get_string(item, "checksum"),
                size_bytes,
                file_order: order,
                is_default_preview: false,
            });
            order += 1;
        }
        return;
    }
    if !files.is_object() {
        return;
    }
    let default_preview = get_string(files, "default_preview");
    let entries = files.get("entries").and_then(Value::as_object);
    let mut seen = BTreeSet::new();
    let mut order: i32 = 0;

    if let Some(ord) = files.get("order").and_then(Value::as_array) {
        for fname_val in ord {
            let Some(fname) = fname_val.as_str() else {
                continue;
            };
            let meta = entries.and_then(|e| e.get(fname));
            out.push(InvenioFile {
                record_id: record_id.clone(),
                filename: fname.to_owned(),
                checksum: meta.and_then(|m| get_string(m, "checksum")),
                size_bytes: meta.and_then(|m| m.get("size")).and_then(Value::as_i64),
                file_order: order,
                is_default_preview: default_preview.as_deref() == Some(fname),
            });
            order += 1;
            seen.insert(fname.to_owned());
        }
    }

    if let Some(map) = entries {
        let mut remaining: Vec<&str> = map
            .keys()
            .filter(|k| !seen.contains(k.as_str()))
            .map(String::as_str)
            .collect();
        remaining.sort_unstable();
        for fname in remaining {
            let meta = map.get(fname);
            out.push(InvenioFile {
                record_id: record_id.clone(),
                filename: fname.to_owned(),
                checksum: meta.and_then(|m| get_string(m, "checksum")),
                size_bytes: meta.and_then(|m| m.get("size")).and_then(Value::as_i64),
                file_order: order,
                is_default_preview: default_preview.as_deref() == Some(fname),
            });
            order += 1;
        }
    }
}

/// Extract `metadata.subjects[]` rows from one record JSON object.
pub fn extract_subjects(obj: &Value, out: &mut Vec<InvenioSubject>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(subjects) = obj
        .get("metadata")
        .and_then(|m| m.get("subjects"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in subjects {
        if !item.is_object() {
            continue;
        }
        out.push(InvenioSubject {
            record_id: record_id.clone(),
            subject: get_string(item, "subject"),
            id: get_string(item, "id"),
            scheme: get_string(item, "scheme"),
        });
    }
}

/// Extract `metadata.dates[]` rows from one record JSON object.
pub fn extract_dates(obj: &Value, out: &mut Vec<InvenioDate>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(dates) = obj
        .get("metadata")
        .and_then(|m| m.get("dates"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in dates {
        if !item.is_object() {
            continue;
        }
        out.push(InvenioDate {
            record_id: record_id.clone(),
            date_value: get_string(item, "date"),
            date_type: id_or_string(item.get("type")),
            description: get_string(item, "description"),
        });
    }
}

/// Extract `parent.communities` rows from one record JSON object.
pub fn extract_communities(obj: &Value, out: &mut Vec<InvenioCommunity>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(comms) = obj
        .get("parent")
        .and_then(|p| p.get("communities"))
        .filter(|c| c.is_object())
    else {
        return;
    };
    let default_id = get_string(comms, "default");
    let mut seen = BTreeSet::new();
    if let Some(entries) = comms.get("entries").and_then(Value::as_array) {
        for e in entries {
            if !e.is_object() {
                continue;
            }
            let community_id = get_string(e, "id").unwrap_or_default();
            let title = e
                .get("metadata")
                .and_then(|md| localized_string(md.get("title")));
            let is_default =
                default_id.as_deref() == Some(community_id.as_str()) && !community_id.is_empty();
            seen.insert(community_id.clone());
            out.push(InvenioCommunity {
                record_id: record_id.clone(),
                community_id,
                slug: get_string(e, "slug"),
                title,
                is_default,
            });
        }
    }
    if let Some(ids) = comms.get("ids").and_then(Value::as_array) {
        for idv in ids {
            let Some(cid) = idv.as_str() else {
                continue;
            };
            if seen.contains(cid) {
                continue;
            }
            let is_default = default_id.as_deref() == Some(cid) && !cid.is_empty();
            out.push(InvenioCommunity {
                record_id: record_id.clone(),
                community_id: cid.to_owned(),
                slug: None,
                title: None,
                is_default,
            });
        }
    }
}

/// Extract GeoJSON `metadata.locations.features[]` rows from one record JSON object.
pub fn extract_locations(obj: &Value, out: &mut Vec<InvenioLocation>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(features) = obj
        .get("metadata")
        .and_then(|m| m.get("locations"))
        .and_then(|l| l.get("features"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for feat in features {
        if !feat.is_object() {
            continue;
        }
        let mut lat = None;
        let mut lon = None;
        if let Some(coords) = feat
            .get("geometry")
            .and_then(|g| g.get("coordinates"))
            .and_then(Value::as_array)
            && coords.len() >= 2
            && let (Some(x), Some(y)) = (coords[0].as_f64(), coords[1].as_f64())
        {
            lon = Some(x);
            lat = Some(y);
        }
        out.push(InvenioLocation {
            record_id: record_id.clone(),
            place: get_string(feat, "place"),
            description: get_string(feat, "description"),
            lat,
            lon,
        });
    }
}

/// Extract `metadata.references[]` rows from one record JSON object.
pub fn extract_references(obj: &Value, out: &mut Vec<InvenioReference>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(refs) = obj
        .get("metadata")
        .and_then(|m| m.get("references"))
        .and_then(Value::as_array)
    else {
        return;
    };
    let mut ordinal: i32 = 0;
    for item in refs {
        if !item.is_object() {
            continue;
        }
        out.push(InvenioReference {
            record_id: record_id.clone(),
            ordinal,
            reference: get_string(item, "reference"),
            identifier: get_string(item, "identifier"),
            scheme: get_string(item, "scheme"),
        });
        ordinal += 1;
    }
}

/// Extract alternate `metadata.identifiers[]` rows from one record JSON object.
pub fn extract_identifiers(obj: &Value, out: &mut Vec<InvenioIdentifier>) {
    let record_id = get_string(obj, "id").unwrap_or_default();
    let Some(ids) = obj
        .get("metadata")
        .and_then(|m| m.get("identifiers"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for item in ids {
        if !item.is_object() {
            continue;
        }
        out.push(InvenioIdentifier {
            record_id: record_id.clone(),
            identifier: get_string(item, "identifier"),
            scheme: get_string(item, "scheme"),
        });
    }
}

/// Stream InvenioRDM records from JSONL, single JSON objects, arrays, or
/// `{"hits":{"hits":[...]}}` envelopes across all 12 normalized tables.
pub fn parse_inveniordm_str(text: &str, max_records: Option<usize>) -> Result<InvenioBundle> {
    let mut bundle = InvenioBundle::default();
    let stream = serde_json::Deserializer::from_str(text).into_iter::<Value>();
    let mut seen = 0usize;

    for item in stream {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        for obj in unwrap_inveniordm_records(&root) {
            if let Some(lim) = max_records
                && seen >= lim
            {
                return Ok(bundle);
            }
            bundle.records.push(extract_record(obj));
            extract_creators(obj, &mut bundle.creators);
            extract_rights(obj, &mut bundle.rights);
            extract_related(obj, &mut bundle.related);
            extract_funding(obj, &mut bundle.funding);
            extract_files(obj, &mut bundle.files);
            extract_subjects(obj, &mut bundle.subjects);
            extract_dates(obj, &mut bundle.dates);
            extract_communities(obj, &mut bundle.communities);
            extract_locations(obj, &mut bundle.locations);
            extract_references(obj, &mut bundle.references);
            extract_identifiers(obj, &mut bundle.identifiers);
            seen += 1;
        }
    }
    Ok(bundle)
}

/// Stream InvenioRDM records from a [`BufRead`] JSONL/NDJSON or single-document source.
pub fn parse_inveniordm_reader<R: BufRead>(
    mut reader: R,
    max_records: Option<usize>,
) -> Result<InvenioBundle> {
    let mut buf = String::new();
    let n = std::io::Read::read_to_string(&mut reader, &mut buf)?;
    if n > MAX_OBJECT_BYTES && !buf.contains('\n') {
        return Err(Error::LimitExceeded(
            "InvenioRDM JSON object exceeds 64 MiB limit".to_owned(),
        ));
    }
    parse_inveniordm_str(&buf, max_records)
}
