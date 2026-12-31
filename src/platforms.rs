//! Normalized JSON/JSONL parsers for Figshare v2/v3, Dataverse Native API,
//! Dryad API v2, and OSF API v2 (JSON:API).
//!
//! Covers all 14 platform tables from `duckdb-arcopolis`:
//! - **Figshare:** [`FigshareArticle`], [`FigshareAuthor`], [`FigshareFile`]
//! - **Dataverse:** [`DataverseDataset`], [`DataverseAuthor`],
//!   [`DataverseField`] (lossless across all metadata blocks), [`DataverseFile`]
//! - **Dryad:** [`DryadDataset`], [`DryadAuthor`], [`DryadRelated`],
//!   [`DryadFunding`]
//! - **OSF:** [`OsfNode`], [`OsfContributor`], [`OsfFile`]

use std::io::BufRead;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result};

/// Maximum single JSON payload size accepted by reader helpers (64 MiB).
pub const MAX_OBJECT_BYTES: usize = 64 * 1024 * 1024;

// ============================================================================
// Figshare v2 / v3
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigshareArticle {
    pub article_id: String,
    pub doi: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub defined_type_name: Option<String>,
    pub published_date: Option<String>,
    pub modified_date: Option<String>,
    pub version: Option<i32>,
    pub license_value: Option<i32>,
    pub license_name: Option<String>,
    pub license_url: Option<String>,
    pub is_embargoed: bool,
    pub embargo_date: Option<String>,
    pub embargo_type: Option<String>,
    pub embargo_reason: Option<String>,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub custom_fields: Option<String>,
    pub references: Vec<String>,
    pub url_public_html: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigshareAuthor {
    pub article_id: String,
    pub ordinal: i32,
    pub author_id: Option<String>,
    pub full_name: Option<String>,
    pub orcid_id: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigshareFile {
    pub article_id: String,
    pub file_id: Option<String>,
    pub name: Option<String>,
    pub size_bytes: Option<i64>,
    pub computed_md5: Option<String>,
    pub mimetype: Option<String>,
    pub download_url: Option<String>,
    pub is_link_only: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigshareBundle {
    pub articles: Vec<FigshareArticle>,
    pub authors: Vec<FigshareAuthor>,
    pub files: Vec<FigshareFile>,
}

// ============================================================================
// Dataverse (Native API JSON / datasetVersion)
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataverseDataset {
    pub dataset_id: String,
    pub identifier: Option<String>,
    pub persistent_url: Option<String>,
    pub protocol: Option<String>,
    pub authority: Option<String>,
    pub publication_date: Option<String>,
    pub publisher: Option<String>,
    pub version_number: Option<i32>,
    pub version_minor_number: Option<i32>,
    pub version_state: Option<String>,
    pub license_name: Option<String>,
    pub license_uri: Option<String>,
    pub terms_of_use: Option<String>,
    pub file_access_request: bool,
    pub title: Option<String>,
    pub description: Option<String>,
    pub subjects: Vec<String>,
    pub keywords: Vec<String>,
    pub dataverse_name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataverseAuthor {
    pub dataset_id: String,
    pub ordinal: i32,
    pub name: Option<String>,
    pub affiliation: Option<String>,
    pub identifier_scheme: Option<String>,
    pub identifier: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataverseField {
    pub dataset_id: String,
    pub block_name: String,
    pub type_name: Option<String>,
    pub type_class: Option<String>,
    pub multiple: bool,
    pub value_json: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataverseFile {
    pub dataset_id: String,
    pub file_id: Option<String>,
    pub label: Option<String>,
    pub directory_label: Option<String>,
    pub content_type: Option<String>,
    pub size_bytes: Option<i64>,
    pub checksum_type: Option<String>,
    pub checksum_value: Option<String>,
    pub restricted: bool,
    pub persistent_id: Option<String>,
    pub categories: Vec<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataverseBundle {
    pub datasets: Vec<DataverseDataset>,
    pub authors: Vec<DataverseAuthor>,
    pub fields: Vec<DataverseField>,
    pub files: Vec<DataverseFile>,
}

// ============================================================================
// Dryad API v2
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryadDataset {
    pub dataset_id: String,
    pub identifier: Option<String>,
    pub title: Option<String>,
    pub abstract_text: Option<String>,
    pub version_number: Option<i32>,
    pub curation_status: Option<String>,
    pub publication_date: Option<String>,
    pub last_modification_date: Option<String>,
    pub license: Option<String>,
    pub keywords: Vec<String>,
    pub methods: Option<String>,
    pub usage_notes: Option<String>,
    pub sharing_link: Option<String>,
    pub storage_size: Option<i64>,
    pub manuscript_number: Option<String>,
    pub field_of_science: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryadAuthor {
    pub dataset_id: String,
    pub ordinal: i32,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
    pub orcid: Option<String>,
    pub affiliation: Option<String>,
    pub affiliation_ror: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryadRelated {
    pub dataset_id: String,
    pub relationship: Option<String>,
    pub identifier_type: Option<String>,
    pub identifier: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryadFunding {
    pub dataset_id: String,
    pub organization: Option<String>,
    pub identifier_type: Option<String>,
    pub identifier: Option<String>,
    pub award_number: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryadBundle {
    pub datasets: Vec<DryadDataset>,
    pub authors: Vec<DryadAuthor>,
    pub related: Vec<DryadRelated>,
    pub funding: Vec<DryadFunding>,
}

// ============================================================================
// OSF API v2 (JSON:API)
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsfNode {
    pub node_id: String,
    pub node_type: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub category: Option<String>,
    pub date_created: Option<String>,
    pub date_modified: Option<String>,
    pub is_public: bool,
    pub is_registration: bool,
    pub is_preprint: bool,
    pub is_fork: bool,
    pub license_id: Option<String>,
    pub tags: Vec<String>,
    pub parent_id: Option<String>,
    pub root_id: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsfContributor {
    pub node_id: String,
    pub user_id: String,
    pub full_name: Option<String>,
    pub bibliographic: bool,
    pub permission: Option<String>,
    pub index: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsfFile {
    pub node_id: String,
    pub file_id: String,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub path: Option<String>,
    pub materialized_path: Option<String>,
    pub size_bytes: Option<i64>,
    pub provider: Option<String>,
    pub md5: Option<String>,
    pub sha256: Option<String>,
    pub date_modified: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsfBundle {
    pub nodes: Vec<OsfNode>,
    pub contributors: Vec<OsfContributor>,
    pub files: Vec<OsfFile>,
}

// ============================================================================
// Shared JSON helpers
// ============================================================================

fn non_empty(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
}

fn id_as_string(val: Option<&Value>) -> Option<String> {
    match val {
        Some(Value::String(s)) => non_empty(Some(s)),
        Some(Value::Number(n)) => n.as_i64().map(|i| i.to_string()),
        _ => None,
    }
}

fn get_str(obj: &Value, key: &str) -> Option<String> {
    match obj.get(key) {
        Some(Value::String(s)) => non_empty(Some(s)),
        _ => None,
    }
}

fn get_bool(obj: &Value, key: &str) -> bool {
    obj.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn get_i64(obj: &Value, key: &str) -> Option<i64> {
    obj.get(key).and_then(Value::as_i64)
}

fn get_i32(obj: &Value, key: &str) -> Option<i32> {
    get_i64(obj, key).and_then(|v| i32::try_from(v).ok())
}

fn rel_data_id(rels: Option<&Value>, rel_name: &str) -> Option<String> {
    id_as_string(
        rels.and_then(|r| r.get(rel_name))
            .and_then(|rel| rel.get("data"))
            .and_then(|d| d.get("id")),
    )
}

fn dataverse_version_obj(obj: &Value) -> &Value {
    if let Some(lv) = obj.get("latestVersion").filter(|v| v.is_object()) {
        return lv;
    }
    if let Some(dv) = obj.get("datasetVersion").filter(|v| v.is_object()) {
        return dv;
    }
    obj
}

fn dataverse_id(obj: &Value) -> String {
    id_as_string(obj.get("id"))
        .or_else(|| get_str(obj, "persistentUrl"))
        .or_else(|| get_str(obj, "identifier"))
        .unwrap_or_default()
}

fn find_dataverse_citation_field<'a>(ver: &'a Value, type_name: &str) -> Option<&'a Value> {
    let fields = ver
        .get("metadataBlocks")
        .and_then(|b| b.get("citation"))
        .and_then(|c| c.get("fields"))
        .and_then(Value::as_array)?;
    fields
        .iter()
        .find(|f| f.get("typeName").and_then(Value::as_str) == Some(type_name))
        .and_then(|f| f.get("value"))
}

fn read_bounded<R: BufRead>(mut reader: R) -> Result<String> {
    let mut buf = String::new();
    let n = std::io::Read::read_to_string(&mut reader, &mut buf)?;
    if n > MAX_OBJECT_BYTES && !buf.contains('\n') {
        return Err(Error::LimitExceeded(
            "JSON object exceeds 64 MiB limit".to_owned(),
        ));
    }
    Ok(buf)
}

// ============================================================================
// Envelope unwrappers
// ============================================================================

/// Expand a parsed JSON value into Figshare article objects.
pub fn unwrap_figshare_articles(root: &Value) -> Vec<&Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().filter(|v| v.is_object()).collect();
    }
    if root.is_object() {
        return vec![root];
    }
    Vec::new()
}

/// Expand a parsed JSON value into Dataverse dataset objects (`data.items[]`,
/// `data`, arrays, or single dataset objects).
pub fn unwrap_dataverse_datasets(root: &Value) -> Vec<&Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().filter(|v| v.is_object()).collect();
    }
    if !root.is_object() {
        return Vec::new();
    }
    if let Some(data) = root.get("data") {
        if let Some(items) = data.get("items").and_then(Value::as_array) {
            return items.iter().filter(|v| v.is_object()).collect();
        }
        if data.is_object() {
            return vec![data];
        }
        if let Some(arr) = data.as_array() {
            return arr.iter().filter(|v| v.is_object()).collect();
        }
    }
    vec![root]
}

/// Expand a parsed JSON value into Dryad dataset objects (`_embedded["stash:datasets"][]`,
/// arrays, or single dataset objects).
pub fn unwrap_dryad_datasets(root: &Value) -> Vec<&Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().filter(|v| v.is_object()).collect();
    }
    if !root.is_object() {
        return Vec::new();
    }
    if let Some(ds) = root
        .get("_embedded")
        .and_then(|e| e.get("stash:datasets"))
        .and_then(Value::as_array)
    {
        return ds.iter().filter(|v| v.is_object()).collect();
    }
    vec![root]
}

/// Expand a parsed JSON value into OSF JSON:API resource objects (`data[]`,
/// `data`, arrays, or single objects).
pub fn unwrap_osf_resources(root: &Value) -> Vec<&Value> {
    if let Some(arr) = root.as_array() {
        return arr.iter().filter(|v| v.is_object()).collect();
    }
    if !root.is_object() {
        return Vec::new();
    }
    if let Some(data) = root.get("data") {
        if let Some(arr) = data.as_array() {
            return arr.iter().filter(|v| v.is_object()).collect();
        }
        if data.is_object() {
            return vec![data];
        }
    }
    vec![root]
}

// ============================================================================
// Figshare extractors & parsers
// ============================================================================

pub fn extract_figshare_article(obj: &Value) -> FigshareArticle {
    let lic = obj.get("license").filter(|v| v.is_object());
    let categories = obj
        .get("categories")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|c| {
                    if c.is_object() {
                        get_str(c, "title")
                    } else {
                        c.as_str().map(str::to_owned)
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let tags = obj
        .get("tags")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let custom_fields = obj
        .get("custom_fields")
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::to_string(v).ok());
    let references = obj
        .get("references")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    FigshareArticle {
        article_id: id_as_string(obj.get("id")).unwrap_or_default(),
        doi: get_str(obj, "doi"),
        title: get_str(obj, "title"),
        description: get_str(obj, "description"),
        defined_type_name: get_str(obj, "defined_type_name"),
        published_date: get_str(obj, "published_date").or_else(|| get_str(obj, "published")),
        modified_date: get_str(obj, "modified_date"),
        version: get_i32(obj, "version"),
        license_value: lic.and_then(|l| get_i32(l, "value")),
        license_name: lic.and_then(|l| get_str(l, "name")),
        license_url: lic.and_then(|l| get_str(l, "url")),
        is_embargoed: get_bool(obj, "is_embargoed"),
        embargo_date: get_str(obj, "embargo_date"),
        embargo_type: get_str(obj, "embargo_type"),
        embargo_reason: get_str(obj, "embargo_reason"),
        categories,
        tags,
        custom_fields,
        references,
        url_public_html: get_str(obj, "url_public_html").or_else(|| get_str(obj, "url")),
    }
}

pub fn extract_figshare_authors(obj: &Value, out: &mut Vec<FigshareAuthor>) {
    let article_id = id_as_string(obj.get("id")).unwrap_or_default();
    let Some(authors) = obj.get("authors").and_then(Value::as_array) else {
        return;
    };
    let mut ordinal: i32 = 0;
    for item in authors {
        if !item.is_object() {
            continue;
        }
        out.push(FigshareAuthor {
            article_id: article_id.clone(),
            ordinal,
            author_id: id_as_string(item.get("id")),
            full_name: get_str(item, "full_name"),
            orcid_id: get_str(item, "orcid_id"),
            is_active: get_bool(item, "is_active"),
        });
        ordinal += 1;
    }
}

pub fn extract_figshare_files(obj: &Value, out: &mut Vec<FigshareFile>) {
    let article_id = id_as_string(obj.get("id")).unwrap_or_default();
    let Some(files) = obj.get("files").and_then(Value::as_array) else {
        return;
    };
    for item in files {
        if !item.is_object() {
            continue;
        }
        out.push(FigshareFile {
            article_id: article_id.clone(),
            file_id: id_as_string(item.get("id")),
            name: get_str(item, "name"),
            size_bytes: get_i64(item, "size"),
            computed_md5: get_str(item, "computed_md5"),
            mimetype: get_str(item, "mimetype"),
            download_url: get_str(item, "download_url"),
            is_link_only: get_bool(item, "is_link_only"),
        });
    }
}

pub fn parse_figshare_str(text: &str, max_records: Option<usize>) -> Result<FigshareBundle> {
    let mut bundle = FigshareBundle::default();
    let mut seen = 0usize;
    for item in serde_json::Deserializer::from_str(text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        for obj in unwrap_figshare_articles(&root) {
            if let Some(lim) = max_records
                && seen >= lim
            {
                return Ok(bundle);
            }
            bundle.articles.push(extract_figshare_article(obj));
            extract_figshare_authors(obj, &mut bundle.authors);
            extract_figshare_files(obj, &mut bundle.files);
            seen += 1;
        }
    }
    Ok(bundle)
}

pub fn parse_figshare_reader<R: BufRead>(
    reader: R,
    max_records: Option<usize>,
) -> Result<FigshareBundle> {
    parse_figshare_str(&read_bounded(reader)?, max_records)
}

// ============================================================================
// Dataverse extractors & parsers
// ============================================================================

pub fn extract_dataverse_dataset(obj: &Value) -> DataverseDataset {
    let ver = dataverse_version_obj(obj);
    let lic = ver.get("license").filter(|v| v.is_object());
    let title = find_dataverse_citation_field(ver, "title")
        .and_then(Value::as_str)
        .and_then(|s| non_empty(Some(s)));
    let description = find_dataverse_citation_field(ver, "dsDescription")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter().find_map(|el| {
                el.get("dsDescriptionValue")
                    .and_then(|dv| get_str(dv, "value"))
            })
        });
    let subjects = find_dataverse_citation_field(ver, "subject")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let keywords = find_dataverse_citation_field(ver, "keyword")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|el| el.get("keywordValue").and_then(|kv| get_str(kv, "value")))
                .collect()
        })
        .unwrap_or_default();

    DataverseDataset {
        dataset_id: dataverse_id(obj),
        identifier: get_str(obj, "identifier"),
        persistent_url: get_str(obj, "persistentUrl"),
        protocol: get_str(obj, "protocol"),
        authority: get_str(obj, "authority"),
        publication_date: get_str(obj, "publicationDate"),
        publisher: get_str(obj, "publisher"),
        version_number: get_i32(ver, "versionNumber"),
        version_minor_number: get_i32(ver, "versionMinorNumber"),
        version_state: get_str(ver, "versionState"),
        license_name: lic.and_then(|l| get_str(l, "name")),
        license_uri: lic.and_then(|l| get_str(l, "uri")),
        terms_of_use: get_str(ver, "termsOfUse"),
        file_access_request: get_bool(ver, "fileAccessRequest"),
        title,
        description,
        subjects,
        keywords,
        dataverse_name: get_str(obj, "name_of_dataverse"),
    }
}

pub fn extract_dataverse_authors(obj: &Value, out: &mut Vec<DataverseAuthor>) {
    let ds_id = dataverse_id(obj);
    let ver = dataverse_version_obj(obj);
    let Some(authors) = find_dataverse_citation_field(ver, "author").and_then(Value::as_array)
    else {
        return;
    };
    let mut ordinal: i32 = 0;
    for el in authors {
        if !el.is_object() {
            continue;
        }
        out.push(DataverseAuthor {
            dataset_id: ds_id.clone(),
            ordinal,
            name: el.get("authorName").and_then(|v| get_str(v, "value")),
            affiliation: el
                .get("authorAffiliation")
                .and_then(|v| get_str(v, "value")),
            identifier_scheme: el
                .get("authorIdentifierScheme")
                .and_then(|v| get_str(v, "value")),
            identifier: el.get("authorIdentifier").and_then(|v| get_str(v, "value")),
        });
        ordinal += 1;
    }
}

pub fn extract_dataverse_fields(obj: &Value, out: &mut Vec<DataverseField>) {
    let ds_id = dataverse_id(obj);
    let ver = dataverse_version_obj(obj);
    let Some(blocks) = ver.get("metadataBlocks").and_then(Value::as_object) else {
        return;
    };
    for (block_name, block_val) in blocks {
        let Some(fields) = block_val.get("fields").and_then(Value::as_array) else {
            continue;
        };
        for f in fields {
            if !f.is_object() {
                continue;
            }
            out.push(DataverseField {
                dataset_id: ds_id.clone(),
                block_name: block_name.clone(),
                type_name: get_str(f, "typeName"),
                type_class: get_str(f, "typeClass"),
                multiple: get_bool(f, "multiple"),
                value_json: f.get("value").and_then(|v| serde_json::to_string(v).ok()),
            });
        }
    }
}

pub fn extract_dataverse_files(obj: &Value, out: &mut Vec<DataverseFile>) {
    let ds_id = dataverse_id(obj);
    let ver = dataverse_version_obj(obj);
    let Some(files) = ver.get("files").and_then(Value::as_array) else {
        return;
    };
    for el in files {
        if !el.is_object() {
            continue;
        }
        let df = el.get("dataFile").filter(|v| v.is_object());
        let cs = df.and_then(|d| d.get("checksum")).filter(|v| v.is_object());
        let categories = el
            .get("categories")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        out.push(DataverseFile {
            dataset_id: ds_id.clone(),
            file_id: df.and_then(|d| id_as_string(d.get("id"))),
            label: get_str(el, "label").or_else(|| df.and_then(|d| get_str(d, "filename"))),
            directory_label: get_str(el, "directoryLabel"),
            content_type: df.and_then(|d| get_str(d, "contentType")),
            size_bytes: df.and_then(|d| get_i64(d, "filesize")),
            checksum_type: cs.and_then(|c| get_str(c, "type")),
            checksum_value: cs.and_then(|c| get_str(c, "value")),
            restricted: get_bool(el, "restricted"),
            persistent_id: df.and_then(|d| get_str(d, "persistentId")),
            categories,
            description: get_str(el, "description")
                .or_else(|| df.and_then(|d| get_str(d, "description"))),
        });
    }
}

pub fn parse_dataverse_str(text: &str, max_records: Option<usize>) -> Result<DataverseBundle> {
    let mut bundle = DataverseBundle::default();
    let mut seen = 0usize;
    for item in serde_json::Deserializer::from_str(text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        for obj in unwrap_dataverse_datasets(&root) {
            if let Some(lim) = max_records
                && seen >= lim
            {
                return Ok(bundle);
            }
            bundle.datasets.push(extract_dataverse_dataset(obj));
            extract_dataverse_authors(obj, &mut bundle.authors);
            extract_dataverse_fields(obj, &mut bundle.fields);
            extract_dataverse_files(obj, &mut bundle.files);
            seen += 1;
        }
    }
    Ok(bundle)
}

pub fn parse_dataverse_reader<R: BufRead>(
    reader: R,
    max_records: Option<usize>,
) -> Result<DataverseBundle> {
    parse_dataverse_str(&read_bounded(reader)?, max_records)
}

// ============================================================================
// Dryad API v2 extractors & parsers
// ============================================================================

pub fn extract_dryad_dataset(obj: &Value) -> DryadDataset {
    let keywords = obj
        .get("keywords")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    DryadDataset {
        dataset_id: id_as_string(obj.get("id")).unwrap_or_default(),
        identifier: get_str(obj, "identifier"),
        title: get_str(obj, "title"),
        abstract_text: get_str(obj, "abstract"),
        version_number: get_i32(obj, "versionNumber"),
        curation_status: get_str(obj, "curationStatus"),
        publication_date: get_str(obj, "publicationDate"),
        last_modification_date: get_str(obj, "lastModificationDate"),
        license: get_str(obj, "license"),
        keywords,
        methods: get_str(obj, "methods"),
        usage_notes: get_str(obj, "usageNotes"),
        sharing_link: get_str(obj, "sharingLink"),
        storage_size: get_i64(obj, "storageSize"),
        manuscript_number: get_str(obj, "manuscriptNumber"),
        field_of_science: get_str(obj, "fieldOfScience"),
    }
}

fn dryad_id(obj: &Value) -> String {
    id_as_string(obj.get("id"))
        .or_else(|| get_str(obj, "identifier"))
        .unwrap_or_default()
}

pub fn extract_dryad_authors(obj: &Value, out: &mut Vec<DryadAuthor>) {
    let ds_id = dryad_id(obj);
    let Some(authors) = obj.get("authors").and_then(Value::as_array) else {
        return;
    };
    let mut ordinal: i32 = 0;
    for item in authors {
        if !item.is_object() {
            continue;
        }
        out.push(DryadAuthor {
            dataset_id: ds_id.clone(),
            ordinal,
            first_name: get_str(item, "firstName"),
            last_name: get_str(item, "lastName"),
            email: get_str(item, "email"),
            orcid: get_str(item, "orcid"),
            affiliation: get_str(item, "affiliation"),
            affiliation_ror: get_str(item, "affiliationROR"),
        });
        ordinal += 1;
    }
}

pub fn extract_dryad_related(obj: &Value, out: &mut Vec<DryadRelated>) {
    let ds_id = dryad_id(obj);
    let Some(rel) = obj.get("relatedWorks").and_then(Value::as_array) else {
        return;
    };
    for item in rel {
        if !item.is_object() {
            continue;
        }
        out.push(DryadRelated {
            dataset_id: ds_id.clone(),
            relationship: get_str(item, "relationship"),
            identifier_type: get_str(item, "identifierType"),
            identifier: get_str(item, "identifier"),
        });
    }
}

pub fn extract_dryad_funding(obj: &Value, out: &mut Vec<DryadFunding>) {
    let ds_id = dryad_id(obj);
    let Some(funders) = obj.get("funders").and_then(Value::as_array) else {
        return;
    };
    for item in funders {
        if !item.is_object() {
            continue;
        }
        out.push(DryadFunding {
            dataset_id: ds_id.clone(),
            organization: get_str(item, "organization"),
            identifier_type: get_str(item, "identifierType"),
            identifier: get_str(item, "identifier"),
            award_number: get_str(item, "awardNumber"),
        });
    }
}

pub fn parse_dryad_str(text: &str, max_records: Option<usize>) -> Result<DryadBundle> {
    let mut bundle = DryadBundle::default();
    let mut seen = 0usize;
    for item in serde_json::Deserializer::from_str(text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        for obj in unwrap_dryad_datasets(&root) {
            if let Some(lim) = max_records
                && seen >= lim
            {
                return Ok(bundle);
            }
            bundle.datasets.push(extract_dryad_dataset(obj));
            extract_dryad_authors(obj, &mut bundle.authors);
            extract_dryad_related(obj, &mut bundle.related);
            extract_dryad_funding(obj, &mut bundle.funding);
            seen += 1;
        }
    }
    Ok(bundle)
}

pub fn parse_dryad_reader<R: BufRead>(
    reader: R,
    max_records: Option<usize>,
) -> Result<DryadBundle> {
    parse_dryad_str(&read_bounded(reader)?, max_records)
}

// ============================================================================
// OSF API v2 (JSON:API) extractors & parsers
// ============================================================================

fn append_osf_contrib_from_obj(default_node_id: &str, item: &Value, out: &mut Vec<OsfContributor>) {
    if !item.is_object() {
        return;
    }
    let rels = item.get("relationships");
    let node_id = rel_data_id(rels, "node").unwrap_or_else(|| default_node_id.to_owned());
    let user_id = rel_data_id(rels, "users").unwrap_or_else(|| {
        let cid = id_as_string(item.get("id")).unwrap_or_default();
        cid.split_once('-')
            .map_or(cid.clone(), |(_, suffix)| suffix.to_owned())
    });
    let attrs = item.get("attributes").filter(|v| v.is_object());
    let full_name = attrs.and_then(|a| get_str(a, "full_name")).or_else(|| {
        item.get("embeds")
            .and_then(|e| e.get("users"))
            .and_then(|u| u.get("data"))
            .and_then(|d| d.get("attributes"))
            .and_then(|a| get_str(a, "full_name"))
    });
    out.push(OsfContributor {
        node_id,
        user_id,
        full_name,
        bibliographic: attrs.is_some_and(|a| get_bool(a, "bibliographic")),
        permission: attrs.and_then(|a| get_str(a, "permission")),
        index: attrs.and_then(|a| get_i32(a, "index")),
    });
}

fn append_osf_file_from_obj(default_node_id: &str, item: &Value, out: &mut Vec<OsfFile>) {
    if !item.is_object() {
        return;
    }
    let rels = item.get("relationships");
    let node_id = rel_data_id(rels, "target")
        .or_else(|| rel_data_id(rels, "node"))
        .unwrap_or_else(|| default_node_id.to_owned());
    let attrs = item.get("attributes").filter(|v| v.is_object());
    let hashes = attrs
        .and_then(|a| a.get("extra"))
        .and_then(|e| e.get("hashes"))
        .filter(|v| v.is_object());
    out.push(OsfFile {
        node_id,
        file_id: id_as_string(item.get("id")).unwrap_or_default(),
        name: attrs.and_then(|a| get_str(a, "name")),
        kind: attrs.and_then(|a| get_str(a, "kind")),
        path: attrs.and_then(|a| get_str(a, "path")),
        materialized_path: attrs.and_then(|a| get_str(a, "materialized_path")),
        size_bytes: attrs.and_then(|a| get_i64(a, "size")),
        provider: attrs.and_then(|a| get_str(a, "provider")),
        md5: hashes.and_then(|h| get_str(h, "md5")),
        sha256: hashes.and_then(|h| get_str(h, "sha256")),
        date_modified: attrs.and_then(|a| get_str(a, "date_modified")),
    });
}

pub fn extract_osf_node(obj: &Value) -> OsfNode {
    let attrs = obj.get("attributes").filter(|v| v.is_object());
    let rels = obj.get("relationships");
    let links = obj.get("links").filter(|v| v.is_object());
    let tags = attrs
        .and_then(|a| a.get("tags"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    OsfNode {
        node_id: id_as_string(obj.get("id")).unwrap_or_default(),
        node_type: get_str(obj, "type"),
        title: attrs.and_then(|a| get_str(a, "title")),
        description: attrs.and_then(|a| get_str(a, "description")),
        category: attrs.and_then(|a| get_str(a, "category")),
        date_created: attrs.and_then(|a| get_str(a, "date_created")),
        date_modified: attrs.and_then(|a| get_str(a, "date_modified")),
        is_public: attrs.is_some_and(|a| get_bool(a, "public")),
        is_registration: attrs.is_some_and(|a| get_bool(a, "registration")),
        is_preprint: attrs.is_some_and(|a| get_bool(a, "preprint")),
        is_fork: attrs.is_some_and(|a| get_bool(a, "fork")),
        license_id: rel_data_id(rels, "license"),
        tags,
        parent_id: rel_data_id(rels, "parent"),
        root_id: rel_data_id(rels, "root"),
        url: links.and_then(|l| get_str(l, "html").or_else(|| get_str(l, "self"))),
    }
}

pub fn extract_osf_contributors(root_or_node: &Value, out: &mut Vec<OsfContributor>) {
    if !root_or_node.is_object() {
        return;
    }
    if root_or_node.get("type").and_then(Value::as_str) == Some("contributors") {
        append_osf_contrib_from_obj("", root_or_node, out);
        return;
    }
    let default_node_id = id_as_string(root_or_node.get("id")).unwrap_or_default();
    if let Some(data) = root_or_node
        .get("embeds")
        .and_then(|e| e.get("contributors"))
        .and_then(|c| c.get("data"))
        .and_then(Value::as_array)
    {
        for item in data {
            append_osf_contrib_from_obj(&default_node_id, item, out);
        }
    }
    if let Some(included) = root_or_node.get("included").and_then(Value::as_array) {
        for item in included {
            if item.is_object() && item.get("type").and_then(Value::as_str) == Some("contributors")
            {
                append_osf_contrib_from_obj("", item, out);
            }
        }
    }
}

pub fn extract_osf_files(root_or_node: &Value, out: &mut Vec<OsfFile>) {
    if !root_or_node.is_object() {
        return;
    }
    if root_or_node.get("type").and_then(Value::as_str) == Some("files") {
        append_osf_file_from_obj("", root_or_node, out);
        return;
    }
    let default_node_id = id_as_string(root_or_node.get("id")).unwrap_or_default();
    if let Some(data) = root_or_node
        .get("embeds")
        .and_then(|e| e.get("files"))
        .and_then(|f| f.get("data"))
        .and_then(Value::as_array)
    {
        for item in data {
            append_osf_file_from_obj(&default_node_id, item, out);
        }
    }
    if let Some(included) = root_or_node.get("included").and_then(Value::as_array) {
        for item in included {
            if item.is_object() && item.get("type").and_then(Value::as_str) == Some("files") {
                append_osf_file_from_obj("", item, out);
            }
        }
    }
}

pub fn parse_osf_str(text: &str, max_records: Option<usize>) -> Result<OsfBundle> {
    let mut bundle = OsfBundle::default();
    let mut seen = 0usize;
    for item in serde_json::Deserializer::from_str(text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        extract_osf_contributors(&root, &mut bundle.contributors);
        extract_osf_files(&root, &mut bundle.files);
        for obj in unwrap_osf_resources(&root) {
            if let Some(lim) = max_records
                && seen >= lim
            {
                return Ok(bundle);
            }
            let rtype = obj.get("type").and_then(Value::as_str).unwrap_or("");
            if rtype == "contributors" {
                extract_osf_contributors(obj, &mut bundle.contributors);
            } else if rtype == "files" {
                extract_osf_files(obj, &mut bundle.files);
            } else {
                bundle.nodes.push(extract_osf_node(obj));
                if !std::ptr::eq(obj, &root) {
                    extract_osf_contributors(obj, &mut bundle.contributors);
                    extract_osf_files(obj, &mut bundle.files);
                }
            }
            seen += 1;
        }
    }
    Ok(bundle)
}

pub fn parse_osf_reader<R: BufRead>(reader: R, max_records: Option<usize>) -> Result<OsfBundle> {
    parse_osf_str(&read_bounded(reader)?, max_records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwrap_envelopes() {
        let dv: Value =
            serde_json::from_str(r#"{"status":"OK","data":{"id":1,"identifier":"FK2/X"}}"#)
                .unwrap();
        assert_eq!(unwrap_dataverse_datasets(&dv).len(), 1);
        let dr: Value =
            serde_json::from_str(r#"{"_embedded":{"stash:datasets":[{"id":9}]}}"#).unwrap();
        assert_eq!(unwrap_dryad_datasets(&dr).len(), 1);
    }
}
