//! Repository citation and deposit manifest readers.
//!
//! - `CITATION.cff` v1.2 parsed via [`yaml_rust2`] (supports multi-document
//!   `---` YAML, single/list `license`, and `identifiers:` DOI fallback).
//! - Legacy `.zenodo.json` parsed via [`serde_json`] (single object, array, or JSONL).
//! - `codemeta.json` JSON-LD parsed via [`serde_json`] (single object, array, or JSONL).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use yaml_rust2::{Yaml, YamlLoader};

use crate::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CitationCffRecord {
    pub cff_version: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub date_released: Option<String>,
    pub license: Option<String>,
    pub doi: Option<String>,
    pub repository_code: Option<String>,
    pub author_names: Vec<String>,
    /// Aligned positionally with `author_names`; empty string when omitted.
    pub author_orcids: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZenodoJsonRecord {
    pub title: Option<String>,
    pub upload_type: Option<String>,
    pub license: Option<String>,
    pub description: Option<String>,
    pub creator_names: Vec<String>,
    pub creator_orcids: Vec<String>,
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodemetaRecord {
    pub name: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub code_repository: Option<String>,
    pub identifier: Option<String>,
    pub author_names: Vec<String>,
    pub author_orcids: Vec<String>,
}

fn yaml_scalar(v: &Yaml) -> Option<String> {
    match v {
        Yaml::String(s) => non_empty(s),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Real(r) => non_empty(r),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

fn yaml_get<'a>(doc: &'a Yaml, key: &str) -> Option<&'a Yaml> {
    doc.as_hash()?.get(&Yaml::String(key.to_owned()))
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_owned())
    }
}

fn json_non_empty(v: Option<&Value>, key: &str) -> Option<String> {
    match v?.get(key) {
        Some(Value::String(s)) => non_empty(s),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn extract_json_license(val: Option<&Value>) -> Option<String> {
    match val? {
        Value::String(s) => non_empty(s),
        Value::Object(_) => json_non_empty(val, "id")
            .or_else(|| json_non_empty(val, "@id"))
            .or_else(|| json_non_empty(val, "url"))
            .or_else(|| json_non_empty(val, "name")),
        Value::Array(arr) => {
            let joined: Vec<String> = arr
                .iter()
                .filter_map(|el| extract_json_license(Some(el)))
                .collect();
            if joined.is_empty() {
                None
            } else {
                Some(joined.join(", "))
            }
        }
        _ => None,
    }
}

/// Parse one or more `CITATION.cff` YAML documents using [`yaml_rust2`].
pub fn parse_citation_cff(yaml_text: &str) -> Result<Vec<CitationCffRecord>> {
    let stripped = yaml_text.strip_prefix('\u{feff}').unwrap_or(yaml_text);
    let docs = YamlLoader::load_from_str(stripped).map_err(|e| Error::Yaml(e.to_string()))?;
    let mut out = Vec::new();

    for doc in docs {
        if doc.as_hash().is_none() {
            continue;
        }
        let mut rec = CitationCffRecord {
            cff_version: yaml_get(&doc, "cff-version").and_then(yaml_scalar),
            title: yaml_get(&doc, "title").and_then(yaml_scalar),
            version: yaml_get(&doc, "version").and_then(yaml_scalar),
            date_released: yaml_get(&doc, "date-released").and_then(yaml_scalar),
            license: yaml_get(&doc, "license").and_then(|v| match v {
                Yaml::Array(arr) => {
                    let parts: Vec<String> = arr.iter().filter_map(yaml_scalar).collect();
                    if parts.is_empty() {
                        None
                    } else {
                        Some(parts.join(", "))
                    }
                }
                _ => yaml_scalar(v),
            }),
            doi: yaml_get(&doc, "doi").and_then(yaml_scalar),
            repository_code: yaml_get(&doc, "repository-code").and_then(yaml_scalar),
            ..Default::default()
        };

        if rec.doi.is_none() {
            if let Some(idents) = yaml_get(&doc, "identifiers").and_then(Yaml::as_vec) {
                for id_entry in idents {
                    let is_doi = yaml_get(id_entry, "type")
                        .and_then(yaml_scalar)
                        .is_some_and(|t| t.eq_ignore_ascii_case("doi"));
                    if is_doi {
                        if let Some(val) = yaml_get(id_entry, "value").and_then(yaml_scalar) {
                            rec.doi = Some(val);
                            break;
                        }
                    }
                }
            }
        }

        if let Some(authors) = yaml_get(&doc, "authors").and_then(Yaml::as_vec) {
            for author in authors {
                let name = yaml_get(author, "name").and_then(yaml_scalar).or_else(|| {
                    let given = yaml_get(author, "given-names").and_then(yaml_scalar);
                    let family = yaml_get(author, "family-names").and_then(yaml_scalar);
                    match (given, family) {
                        (Some(g), Some(f)) => Some(format!("{g} {f}")),
                        (None, Some(f)) => Some(f),
                        (Some(g), None) => Some(g),
                        (None, None) => None,
                    }
                });
                let orcid = yaml_get(author, "orcid")
                    .and_then(yaml_scalar)
                    .unwrap_or_default();
                if let Some(n) = name {
                    rec.author_names.push(n);
                    rec.author_orcids.push(orcid);
                } else if !orcid.is_empty() {
                    rec.author_names.push(String::new());
                    rec.author_orcids.push(orcid);
                }
            }
        }

        if rec.cff_version.is_some()
            || rec.title.is_some()
            || rec.doi.is_some()
            || !rec.author_names.is_empty()
        {
            out.push(rec);
        }
    }

    Ok(out)
}

fn extract_zenodo(obj: &Value) -> ZenodoJsonRecord {
    let mut creator_names = Vec::new();
    let mut creator_orcids = Vec::new();
    if let Some(creators) = obj.get("creators").and_then(Value::as_array) {
        for cr in creators {
            if !cr.is_object() {
                continue;
            }
            creator_names.push(json_non_empty(Some(cr), "name").unwrap_or_default());
            creator_orcids.push(json_non_empty(Some(cr), "orcid").unwrap_or_default());
        }
    }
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

    ZenodoJsonRecord {
        title: json_non_empty(Some(obj), "title"),
        upload_type: json_non_empty(Some(obj), "upload_type"),
        license: extract_json_license(obj.get("license")),
        description: json_non_empty(Some(obj), "description"),
        creator_names,
        creator_orcids,
        keywords,
    }
}

/// Parse legacy `.zenodo.json` (single object, JSON array, or JSONL stream).
pub fn parse_zenodo_json(json_text: &str) -> Result<Vec<ZenodoJsonRecord>> {
    let mut out = Vec::new();
    for item in serde_json::Deserializer::from_str(json_text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        if let Some(arr) = root.as_array() {
            out.extend(arr.iter().filter(|v| v.is_object()).map(extract_zenodo));
        } else if root.is_object() {
            out.push(extract_zenodo(&root));
        }
    }
    Ok(out)
}

fn push_codemeta_author(author: &Value, names: &mut Vec<String>, orcids: &mut Vec<String>) {
    if !author.is_object() {
        return;
    }
    let name = json_non_empty(Some(author), "name")
        .or_else(|| {
            let given = json_non_empty(Some(author), "givenName");
            let family = json_non_empty(Some(author), "familyName");
            match (given, family) {
                (Some(g), Some(f)) => Some(format!("{g} {f}")),
                (None, Some(f)) => Some(f),
                (Some(g), None) => Some(g),
                (None, None) => None,
            }
        })
        .unwrap_or_default();

    let orcid = json_non_empty(Some(author), "orcid")
        .or_else(|| {
            json_non_empty(Some(author), "@id")
                .or_else(|| json_non_empty(Some(author), "id"))
                .filter(|s| s.contains("orcid.org"))
        })
        .unwrap_or_default();

    names.push(name);
    orcids.push(orcid);
}

fn extract_codemeta(obj: &Value) -> CodemetaRecord {
    let identifier =
        match obj.get("identifier") {
            Some(Value::String(s)) => non_empty(s),
            Some(id_obj @ Value::Object(_)) => json_non_empty(Some(id_obj), "value")
                .or_else(|| json_non_empty(Some(id_obj), "@id")),
            Some(Value::Array(arr)) => arr.first().and_then(|first| match first {
                Value::String(s) => non_empty(s),
                Value::Object(_) => json_non_empty(Some(first), "value")
                    .or_else(|| json_non_empty(Some(first), "@id")),
                _ => None,
            }),
            _ => None,
        };

    let mut author_names = Vec::new();
    let mut author_orcids = Vec::new();
    match obj.get("author") {
        Some(Value::Array(arr)) => {
            for a in arr {
                push_codemeta_author(a, &mut author_names, &mut author_orcids);
            }
        }
        Some(a @ Value::Object(_)) => {
            push_codemeta_author(a, &mut author_names, &mut author_orcids);
        }
        _ => {}
    }

    CodemetaRecord {
        name: json_non_empty(Some(obj), "name"),
        version: json_non_empty(Some(obj), "version")
            .or_else(|| json_non_empty(Some(obj), "softwareVersion")),
        license: extract_json_license(obj.get("license")),
        code_repository: json_non_empty(Some(obj), "codeRepository"),
        identifier,
        author_names,
        author_orcids,
    }
}

/// Parse `codemeta.json` JSON-LD (single object, JSON array, or JSONL stream).
pub fn parse_codemeta_json(json_text: &str) -> Result<Vec<CodemetaRecord>> {
    let mut out = Vec::new();
    for item in serde_json::Deserializer::from_str(json_text).into_iter::<Value>() {
        let root = item.map_err(|e| Error::Json(e.to_string()))?;
        if let Some(arr) = root.as_array() {
            out.extend(arr.iter().filter(|v| v.is_object()).map(extract_codemeta));
        } else if root.is_object() {
            out.push(extract_codemeta(&root));
        }
    }
    Ok(out)
}
