//! Transport-agnostic OAI-PMH v2.0 harvesting and InvenioRDM query/write
//! workflows in exact parity with `duckdb-arcopolis`'s `src/core/online.cpp`.
//!
//! This module introduces **zero HTTP, TLS, or async runtime dependencies** and
//! works on `wasm32`: callers supply any [`HttpTransport`] implementation (such
//! as a closure wrapping `ureq`, `reqwest`, or an in-memory test mock).
//!
//! Safety guarantees mirroring `duckdb-arcopolis`:
//! - Non-loopback plaintext `http://` endpoints are refused.
//! - Bearer tokens can be read strictly from environment variables via
//!   [`read_token_env`] / [`token_env_present`] and are redacted from error
//!   messages via [`redact_secret`].
//! - All mutating InvenioRDM workflows default to dry-run (`apply = false`) and
//!   gate publishing explicitly (`publish = false`).
//! - Newly unlocked edit drafts are automatically discarded (`DELETE /draft`)
//!   if a metadata `PUT` or file upload step fails.
//! - `ensure_edit_draft` only falls back to `POST /draft` on HTTP `404` (never
//!   on `401`/`403`/transport errors).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::inveniordm::unwrap_inveniordm_records;
use crate::oai::{
    OaiIdentify, OaiMetadataFormat, OaiRecord, OaiSet, extract_oai_error,
    extract_oai_resumption_token, parse_oai_document_xml, parse_oai_identify_xml,
    parse_oai_metadata_formats_xml, parse_oai_sets_xml,
};
use crate::{Error, Result};

pub const DEFAULT_ZENODO_ENDPOINT: &str = "https://zenodo.org";
pub const SANDBOX_ZENODO_ENDPOINT: &str = "https://sandbox.zenodo.org";
pub const DEFAULT_ZENODO_TOKEN_ENV: &str = "ZENODO_TOKEN";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub content_type: Option<String>,
    pub accept: Option<String>,
    /// Request payload for `POST`/`PUT` (JSON or raw file bytes).
    pub body: Vec<u8>,
    /// Optional secret bearer token; NEVER log or include in error messages.
    pub bearer_token: Option<String>,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: HttpMethod::Get,
            url: url.into(),
            content_type: None,
            accept: None,
            body: Vec::new(),
            bearer_token: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpReply {
    /// HTTP status code (`0` on transport/config error).
    pub status: i32,
    pub body: String,
    /// Non-empty on transport/config error.
    pub error: Option<String>,
}

impl HttpReply {
    pub fn is_ok(&self) -> bool {
        self.error.as_deref().is_none_or(str::is_empty) && (200..300).contains(&self.status)
    }
}

/// Pluggable HTTP transport used by all functions in [`crate::online`].
///
/// Automatically implemented for any `FnMut(&HttpRequest) -> HttpReply`.
pub trait HttpTransport {
    fn send(&mut self, request: &HttpRequest) -> HttpReply;
}

impl<F> HttpTransport for F
where
    F: FnMut(&HttpRequest) -> HttpReply,
{
    fn send(&mut self, request: &HttpRequest) -> HttpReply {
        (self)(request)
    }
}

/// Structured result returned by authenticated write / dry-run operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MutationResult {
    pub action: String,
    pub endpoint: String,
    pub record_id: String,
    pub dry_run: bool,
    pub status_code: i32,
    pub applied: bool,
    pub published: bool,
    pub draft_discarded: bool,
    pub diff_summary: String,
    pub message: String,
}

impl MutationResult {
    fn new(action: &str, endpoint: &str, record_id: &str, apply: bool) -> Self {
        Self {
            action: action.to_owned(),
            endpoint: resolve_endpoint(endpoint, false),
            record_id: record_id.trim().to_owned(),
            dry_run: !apply,
            status_code: 0,
            applied: false,
            published: false,
            draft_discarded: false,
            diff_summary: String::new(),
            message: String::new(),
        }
    }
}

/// Result of [`merge_inveniordm_metadata`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedMetadata {
    pub draft_json: String,
    pub diff_summary: String,
    pub changed_keys: Vec<String>,
}

/// Options for [`harvest_oai_pages`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OaiHarvestOptions<'a> {
    pub metadata_prefix: &'a str,
    pub from_date: Option<&'a str>,
    pub until_date: Option<&'a str>,
    pub set_spec: Option<&'a str>,
    pub max_pages: Option<usize>,
    pub max_records: Option<usize>,
}

/// Options for [`search_inveniordm_records`] and [`search_inveniordm_user_records`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InvenioSearchOptions<'a> {
    pub all_versions: bool,
    pub page_size: Option<usize>,
    pub max_pages: Option<usize>,
    pub max_records: Option<usize>,
    pub sort: Option<&'a str>,
    pub bearer_token: Option<&'a str>,
}

fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn truncate_for_diff(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        return s.to_owned();
    }
    let keep = max_len.saturating_sub(3);
    let mut end = keep.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &s[..end])
}

fn safe_error(reply: &HttpReply, secret: &str, fallback: &str) -> String {
    let raw = if let Some(err) = reply.error.as_deref().filter(|s| !s.is_empty()) {
        err.to_owned()
    } else if !reply.body.is_empty() {
        truncate_for_diff(&reply.body, 240)
    } else {
        fallback.to_owned()
    };
    redact_secret(&raw, secret)
}

fn require_auth_and_security(bearer_token: &str, res: &mut MutationResult) -> bool {
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return false;
    }
    if bearer_token.is_empty() {
        res.message = "missing API token environment variable (e.g. ZENODO_TOKEN)".to_owned();
        return false;
    }
    true
}

/// Resolve endpoint URL (explicit wins, else sandbox/production Zenodo default)
/// and trim trailing `/`.
pub fn resolve_endpoint(explicit_endpoint: &str, sandbox: bool) -> String {
    let trimmed = explicit_endpoint.trim();
    let ep = if trimmed.is_empty() {
        if sandbox {
            SANDBOX_ZENODO_ENDPOINT
        } else {
            DEFAULT_ZENODO_ENDPOINT
        }
    } else {
        trimmed
    };
    ep.trim_end_matches('/').to_owned()
}

/// Returns `true` for `http(s)://localhost`, `127.0.0.1`, or `[::1]`.
pub fn is_loopback_url(url: &str) -> bool {
    let rest = if starts_with_ignore_ascii_case(url, "http://") {
        &url[7..]
    } else if starts_with_ignore_ascii_case(url, "https://") {
        &url[8..]
    } else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = if let Some(after_open) = authority.strip_prefix('[') {
        let Some(rb) = after_open.find(']') else {
            return false;
        };
        &after_open[..rb]
    } else if let Some((h, _port)) = authority.rsplit_once(':') {
        h
    } else {
        authority
    };
    let lower = host.to_ascii_lowercase();
    lower == "localhost" || lower == "127.0.0.1" || lower == "::1"
}

/// Reject non-HTTP(S) schemes and plaintext `http://` to non-loopback hosts.
pub fn validate_endpoint_security(url: &str) -> Result<()> {
    if starts_with_ignore_ascii_case(url, "https://")
        || (starts_with_ignore_ascii_case(url, "http://") && is_loopback_url(url))
    {
        return Ok(());
    }
    Err(Error::Security(
        "refusing non-HTTPS remote endpoint (use https://, or http:// only on localhost/127.0.0.1/[::1])"
            .to_owned(),
    ))
}

/// RFC 3986 percent-encoding for URL query and path segments.
pub fn url_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push('%');
            out.push(char::from(HEX[(b >> 4) as usize]));
            out.push(char::from(HEX[(b & 0x0F) as usize]));
        }
    }
    out
}

/// Extract the basename from a local file path (handles both `/` and `\`).
pub fn path_basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Returns `true` when the named environment variable (defaulting to
/// `ZENODO_TOKEN`) is set and non-empty.
pub fn token_env_present(env_name: Option<&str>) -> bool {
    read_token_env(env_name).is_some()
}

/// Read bearer token from the named environment variable (defaulting to
/// `ZENODO_TOKEN`).
pub fn read_token_env(env_name: Option<&str>) -> Option<String> {
    let key = env_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_ZENODO_TOKEN_ENV);
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

/// Replace all occurrences of `secret` in `text` with `"[REDACTED]"`.
pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_owned();
    }
    text.replace(secret, "[REDACTED]")
}

/// Build InvenioRDM file-initialization JSON: `[{"key":"<filename>"}]`.
pub fn build_file_init_json(filename: &str) -> String {
    serde_json::json!([{ "key": filename }]).to_string()
}

/// Merge a JSON metadata patch into an existing InvenioRDM record JSON object,
/// preserving top-level `pids`/`access`/`custom_fields`/`files` and applying
/// RFC 7396 `null` key deletion.
pub fn merge_inveniordm_metadata(
    existing_record_json: &str,
    patch_json: &str,
) -> Result<MergedMetadata> {
    let existing: Value = serde_json::from_str(existing_record_json)
        .map_err(|e| Error::Json(format!("existing record is not a valid JSON object: {e}")))?;
    if !existing.is_object() {
        return Err(Error::Json(
            "existing record is not a valid JSON object".to_owned(),
        ));
    }
    let patch: Value = serde_json::from_str(patch_json)
        .map_err(|e| Error::Json(format!("patch_json must be a valid JSON object: {e}")))?;
    let Some(patch_obj) = patch.as_object() else {
        return Err(Error::Json(
            "patch_json must be a valid JSON object".to_owned(),
        ));
    };

    let patch_meta = patch_obj
        .get("metadata")
        .and_then(Value::as_object)
        .unwrap_or(patch_obj);

    let mut merged_meta = existing
        .get("metadata")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();

    let mut changed_keys = Vec::new();
    let mut diffs = Vec::new();

    for (k, v) in patch_meta {
        let old_val = merged_meta.get(k);
        let old_ser = old_val
            .and_then(|ov| serde_json::to_string(ov).ok())
            .unwrap_or_else(|| "null".to_owned());
        let new_ser = serde_json::to_string(v).unwrap_or_else(|_| "null".to_owned());
        if v.is_null() {
            if old_val.is_none() {
                continue;
            }
            changed_keys.push(k.clone());
            diffs.push(format!(
                "{k}: {} -> <removed>",
                truncate_for_diff(&old_ser, 80)
            ));
            merged_meta.remove(k);
            continue;
        }
        if old_ser == new_ser {
            continue;
        }
        changed_keys.push(k.clone());
        diffs.push(format!(
            "{k}: {} -> {}",
            truncate_for_diff(&old_ser, 80),
            truncate_for_diff(&new_ser, 80)
        ));
        merged_meta.insert(k.clone(), v.clone());
    }

    let mut draft_payload = Map::new();
    for top_key in ["pids", "access", "custom_fields", "files"] {
        if let Some(pv) = patch_obj.get(top_key).filter(|v| v.is_object()) {
            draft_payload.insert(top_key.to_owned(), pv.clone());
        } else if let Some(ev) = existing.get(top_key).filter(|v| v.is_object()) {
            draft_payload.insert(top_key.to_owned(), ev.clone());
        }
    }
    draft_payload.insert("metadata".to_owned(), Value::Object(merged_meta));

    let draft_json = serde_json::to_string(&Value::Object(draft_payload))
        .map_err(|e| Error::Json(e.to_string()))?;
    let diff_summary = if diffs.is_empty() {
        "no changes".to_owned()
    } else {
        diffs.join("; ")
    };

    Ok(MergedMetadata {
        draft_json,
        diff_summary,
        changed_keys,
    })
}

/// Harvest OAI-PMH v2.0 `ListRecords` across `<resumptionToken>` pages with
/// loop detection and `<error>` handling (`noRecordsMatch` returns `Ok(vec![])`).
pub fn harvest_oai_pages<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    options: &OaiHarvestOptions<'_>,
) -> Result<Vec<OaiRecord>> {
    validate_endpoint_security(endpoint)?;
    let max_pages = options.max_pages.filter(|&n| n > 0).unwrap_or(10);
    let base = resolve_endpoint(endpoint, false);
    let prefix = {
        let p = options.metadata_prefix.trim();
        if p.is_empty() { "oai_dc" } else { p }
    };

    let mut out = Vec::new();
    let mut token = String::new();
    let mut seen_tokens = BTreeSet::new();

    for _ in 0..max_pages {
        let mut url = format!("{base}?verb=ListRecords");
        if token.is_empty() {
            url.push_str("&metadataPrefix=");
            url.push_str(&url_encode(prefix));
            if let Some(from) = options.from_date.filter(|s| !s.is_empty()) {
                url.push_str("&from=");
                url.push_str(&url_encode(from));
            }
            if let Some(until) = options.until_date.filter(|s| !s.is_empty()) {
                url.push_str("&until=");
                url.push_str(&url_encode(until));
            }
            if let Some(set_spec) = options.set_spec.filter(|s| !s.is_empty()) {
                url.push_str("&set=");
                url.push_str(&url_encode(set_spec));
            }
        } else {
            url.push_str("&resumptionToken=");
            url.push_str(&url_encode(&token));
        }

        let mut req = HttpRequest::get(url);
        req.accept = Some("application/xml, text/xml".to_owned());
        let reply = http.send(&req);
        if !reply.is_ok() {
            return Err(Error::Protocol(safe_error(
                &reply,
                "",
                &format!("OAI-PMH request failed with HTTP {}", reply.status),
            )));
        }
        if let Some((code, msg)) = extract_oai_error(&reply.body) {
            if code.eq_ignore_ascii_case("norecordsmatch") {
                return Ok(out);
            }
            return Err(Error::Protocol(format!("OAI-PMH error ({code}): {msg}")));
        }

        let recs = parse_oai_document_xml(&reply.body)?;
        for r in recs {
            if options.max_records.is_some_and(|lim| out.len() >= lim) {
                return Ok(out);
            }
            out.push(r);
        }

        let Some(next_token) = extract_oai_resumption_token(&reply.body) else {
            return Ok(out);
        };
        if !seen_tokens.insert(next_token.clone()) {
            return Err(Error::Protocol(
                "OAI-PMH server repeated resumptionToken; stopping harvest".to_owned(),
            ));
        }
        token = next_token;
    }

    Ok(out)
}

/// Fetch and parse an OAI-PMH v2.0 `Identify` response.
pub fn fetch_oai_identify<T: HttpTransport>(http: &mut T, endpoint: &str) -> Result<OaiIdentify> {
    validate_endpoint_security(endpoint)?;
    let mut req = HttpRequest::get(format!(
        "{}?verb=Identify",
        resolve_endpoint(endpoint, false)
    ));
    req.accept = Some("application/xml, text/xml".to_owned());
    let reply = http.send(&req);
    if !reply.is_ok() {
        return Err(Error::Protocol(safe_error(
            &reply,
            "",
            &format!("OAI-PMH Identify failed with HTTP {}", reply.status),
        )));
    }
    parse_oai_identify_xml(&reply.body)
}

/// Fetch and paginate OAI-PMH v2.0 `ListSets` (`noSetHierarchy` returns `Ok(vec![])`).
pub fn fetch_oai_sets<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    max_pages: Option<usize>,
) -> Result<Vec<OaiSet>> {
    validate_endpoint_security(endpoint)?;
    let max_pages = max_pages.filter(|&n| n > 0).unwrap_or(10);
    let base = resolve_endpoint(endpoint, false);
    let mut out = Vec::new();
    let mut token = String::new();
    let mut seen_tokens = BTreeSet::new();

    for _ in 0..max_pages {
        let mut url = format!("{base}?verb=ListSets");
        if !token.is_empty() {
            url.push_str("&resumptionToken=");
            url.push_str(&url_encode(&token));
        }
        let mut req = HttpRequest::get(url);
        req.accept = Some("application/xml, text/xml".to_owned());
        let reply = http.send(&req);
        if !reply.is_ok() {
            return Err(Error::Protocol(safe_error(
                &reply,
                "",
                &format!("OAI-PMH ListSets failed with HTTP {}", reply.status),
            )));
        }
        if let Some((code, msg)) = extract_oai_error(&reply.body) {
            if code.eq_ignore_ascii_case("nosethierarchy") {
                return Ok(out);
            }
            return Err(Error::Protocol(format!("OAI-PMH error ({code}): {msg}")));
        }
        out.extend(parse_oai_sets_xml(&reply.body)?);
        let Some(next_token) = extract_oai_resumption_token(&reply.body) else {
            return Ok(out);
        };
        if !seen_tokens.insert(next_token.clone()) {
            return Err(Error::Protocol(
                "OAI-PMH server repeated resumptionToken; stopping ListSets".to_owned(),
            ));
        }
        token = next_token;
    }

    Ok(out)
}

/// Fetch OAI-PMH v2.0 `ListMetadataFormats` (optionally scoped to one `identifier`).
pub fn fetch_oai_metadata_formats<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    identifier: Option<&str>,
) -> Result<Vec<OaiMetadataFormat>> {
    validate_endpoint_security(endpoint)?;
    let mut url = format!(
        "{}?verb=ListMetadataFormats",
        resolve_endpoint(endpoint, false)
    );
    if let Some(id) = identifier.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&identifier=");
        url.push_str(&url_encode(id));
    }
    let mut req = HttpRequest::get(url);
    req.accept = Some("application/xml, text/xml".to_owned());
    let reply = http.send(&req);
    if !reply.is_ok() {
        return Err(Error::Protocol(safe_error(
            &reply,
            "",
            &format!(
                "OAI-PMH ListMetadataFormats failed with HTTP {}",
                reply.status
            ),
        )));
    }
    if let Some((code, msg)) = extract_oai_error(&reply.body) {
        return Err(Error::Protocol(format!("OAI-PMH error ({code}): {msg}")));
    }
    parse_oai_metadata_formats_xml(&reply.body)
}

/// Fetch one InvenioRDM record JSON document via `GET /api/records/{id}`.
pub fn fetch_inveniordm_record<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: Option<&str>,
) -> Result<String> {
    validate_endpoint_security(endpoint)?;
    let id = record_id.trim();
    if id.is_empty() {
        return Err(Error::Protocol("record_id must not be empty".to_owned()));
    }
    let mut req = HttpRequest::get(format!(
        "{}/api/records/{}",
        resolve_endpoint(endpoint, false),
        url_encode(id)
    ));
    req.accept = Some("application/json".to_owned());
    req.bearer_token = bearer_token.filter(|s| !s.is_empty()).map(str::to_owned);
    let reply = http.send(&req);
    if !reply.is_ok() {
        return Err(Error::Protocol(safe_error(
            &reply,
            bearer_token.unwrap_or(""),
            &format!(
                "InvenioRDM GET /api/records/{id} failed with HTTP {}",
                reply.status
            ),
        )));
    }
    Ok(reply.body)
}

fn search_inveniordm_path<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    api_path: &str,
    query: &str,
    options: &InvenioSearchOptions<'_>,
) -> Result<Vec<String>> {
    validate_endpoint_security(endpoint)?;
    let page_size = options
        .page_size
        .filter(|&n| n > 0 && n <= 100)
        .unwrap_or(25);
    let max_pages = options.max_pages.filter(|&n| n > 0).unwrap_or(4);
    let base = resolve_endpoint(endpoint, false);
    let sort_trimmed = options.sort.map(str::trim).unwrap_or("");
    let bearer = options.bearer_token.unwrap_or("");

    let mut out = Vec::new();
    for page in 1..=max_pages {
        let mut url = format!(
            "{base}{api_path}?q={}&allversions={}&size={page_size}&page={page}",
            url_encode(query),
            if options.all_versions { "1" } else { "0" }
        );
        if !sort_trimmed.is_empty() {
            url.push_str("&sort=");
            url.push_str(&url_encode(sort_trimmed));
        }
        let mut req = HttpRequest::get(url);
        req.accept = Some("application/json".to_owned());
        req.bearer_token = (!bearer.is_empty()).then(|| bearer.to_owned());
        let reply = http.send(&req);
        if !reply.is_ok() {
            return Err(Error::Protocol(safe_error(
                &reply,
                bearer,
                &format!("InvenioRDM search failed with HTTP {}", reply.status),
            )));
        }
        let root: Value = serde_json::from_str(&reply.body)
            .map_err(|e| Error::Json(format!("malformed InvenioRDM search JSON: {e}")))?;
        let hits = unwrap_inveniordm_records(&root);
        if hits.is_empty() {
            break;
        }
        for rec in &hits {
            if options.max_records.is_some_and(|lim| out.len() >= lim) {
                return Ok(out);
            }
            out.push(serde_json::to_string(rec).map_err(|e| Error::Json(e.to_string()))?);
        }
        if hits.len() < page_size {
            break;
        }
    }
    Ok(out)
}

/// Search/paginate public InvenioRDM records via `GET /api/records`.
pub fn search_inveniordm_records<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    query: &str,
    options: &InvenioSearchOptions<'_>,
) -> Result<Vec<String>> {
    search_inveniordm_path(http, endpoint, "/api/records", query, options)
}

/// Search/paginate the authenticated user's own records/drafts via
/// `GET /api/user/records`.
pub fn search_inveniordm_user_records<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    query: &str,
    options: &InvenioSearchOptions<'_>,
) -> Result<Vec<String>> {
    if options.bearer_token.is_none_or(str::is_empty) {
        return Err(Error::Security(
            "missing API token environment variable (required for /api/user/records)".to_owned(),
        ));
    }
    search_inveniordm_path(http, endpoint, "/api/user/records", query, options)
}

struct DraftUnlock {
    created_draft: bool,
    draft_json: String,
    last_status: i32,
}

fn ensure_edit_draft<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: &str,
) -> std::result::Result<DraftUnlock, (i32, String)> {
    let draft_url = format!("{endpoint}/api/records/{}/draft", url_encode(record_id));
    let mut get_req = HttpRequest::get(draft_url.clone());
    get_req.accept = Some("application/json".to_owned());
    get_req.bearer_token = Some(bearer_token.to_owned());
    let get_reply = http.send(&get_req);
    if get_reply.error.as_deref().is_some_and(|e| !e.is_empty()) {
        return Err((
            get_reply.status,
            safe_error(&get_reply, bearer_token, "failed checking existing draft"),
        ));
    }
    if get_reply.is_ok() {
        return Ok(DraftUnlock {
            created_draft: false,
            draft_json: get_reply.body,
            last_status: get_reply.status,
        });
    }
    if get_reply.status != 404 {
        return Err((
            get_reply.status,
            safe_error(&get_reply, bearer_token, "failed checking existing draft"),
        ));
    }

    let post_req = HttpRequest {
        method: HttpMethod::Post,
        url: draft_url,
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: b"{}".to_vec(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let post_reply = http.send(&post_req);
    if !post_reply.is_ok() {
        return Err((
            post_reply.status,
            safe_error(&post_reply, bearer_token, "failed unlocking edit draft"),
        ));
    }
    Ok(DraftUnlock {
        created_draft: true,
        draft_json: post_reply.body,
        last_status: post_reply.status,
    })
}

fn discard_draft<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: &str,
) -> bool {
    let del_req = HttpRequest {
        method: HttpMethod::Delete,
        url: format!("{endpoint}/api/records/{}/draft", url_encode(record_id)),
        content_type: None,
        accept: Some("application/json".to_owned()),
        body: Vec::new(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    http.send(&del_req).is_ok()
}

/// Dry-run-by-default metadata update workflow targeting
/// `/api/records/{id}/draft`. Auto-discards a newly unlocked edit draft if
/// `PUT` fails.
pub fn update_inveniordm_metadata<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    patch_json: &str,
    bearer_token: &str,
    apply: bool,
    publish: bool,
) -> MutationResult {
    let mut res = MutationResult::new("update_metadata", endpoint, record_id, apply);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }

    let mut existing_json = None;
    if !bearer_token.is_empty() && !res.record_id.is_empty() {
        let mut dreq = HttpRequest::get(format!(
            "{}/api/records/{}/draft",
            res.endpoint,
            url_encode(&res.record_id)
        ));
        dreq.accept = Some("application/json".to_owned());
        dreq.bearer_token = Some(bearer_token.to_owned());
        let dreply = http.send(&dreq);
        if dreply.error.as_deref().is_some_and(|e| !e.is_empty()) {
            res.status_code = dreply.status;
            res.message = safe_error(&dreply, bearer_token, "failed checking existing draft");
            return res;
        }
        if dreply.is_ok() {
            existing_json = Some(dreply.body);
        } else if dreply.status != 404 {
            res.status_code = dreply.status;
            res.message = safe_error(&dreply, bearer_token, "failed checking existing draft");
            return res;
        }
    }
    let existing_json = match existing_json {
        Some(j) => j,
        None => {
            match fetch_inveniordm_record(
                http,
                &res.endpoint,
                &res.record_id,
                (!bearer_token.is_empty()).then_some(bearer_token),
            ) {
                Ok(j) => j,
                Err(e) => {
                    res.message = e.to_string();
                    return res;
                }
            }
        }
    };

    let merged = match merge_inveniordm_metadata(&existing_json, patch_json) {
        Ok(m) => m,
        Err(e) => {
            res.message = e.to_string();
            return res;
        }
    };
    res.diff_summary = merged.diff_summary;

    if !apply {
        res.status_code = 200;
        res.message = if merged.changed_keys.is_empty() {
            "dry-run: no metadata changes".to_owned()
        } else {
            format!(
                "dry-run: pass apply = true to update draft{}",
                if publish { " and publish" } else { "" }
            )
        };
        return res;
    }

    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }
    if merged.changed_keys.is_empty() {
        res.status_code = 200;
        res.message = "no-op: metadata already matches patch".to_owned();
        return res;
    }

    let unlock = match ensure_edit_draft(http, &res.endpoint, &res.record_id, bearer_token) {
        Ok(u) => {
            res.status_code = u.last_status;
            u
        }
        Err((status, msg)) => {
            res.status_code = status;
            res.message = msg;
            return res;
        }
    };

    let final_merged = match merge_inveniordm_metadata(&unlock.draft_json, patch_json) {
        Ok(m) => m,
        Err(e) => {
            if unlock.created_draft {
                res.draft_discarded =
                    discard_draft(http, &res.endpoint, &res.record_id, bearer_token);
            }
            res.message = e.to_string();
            return res;
        }
    };

    let put_req = HttpRequest {
        method: HttpMethod::Put,
        url: format!(
            "{}/api/records/{}/draft",
            res.endpoint,
            url_encode(&res.record_id)
        ),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: final_merged.draft_json.into_bytes(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let put_reply = http.send(&put_req);
    res.status_code = put_reply.status;
    if !put_reply.is_ok() {
        if unlock.created_draft {
            res.draft_discarded = discard_draft(http, &res.endpoint, &res.record_id, bearer_token);
        }
        res.message = format!(
            "{}{}",
            safe_error(&put_reply, bearer_token, "PUT /draft failed"),
            if res.draft_discarded {
                " (newly unlocked draft discarded)"
            } else {
                ""
            }
        );
        return res;
    }
    res.applied = true;

    if publish {
        let pub_req = HttpRequest {
            method: HttpMethod::Post,
            url: format!(
                "{}/api/records/{}/draft/actions/publish",
                res.endpoint,
                url_encode(&res.record_id)
            ),
            content_type: Some("application/json".to_owned()),
            accept: Some("application/json".to_owned()),
            body: b"{}".to_vec(),
            bearer_token: Some(bearer_token.to_owned()),
        };
        let pub_reply = http.send(&pub_req);
        res.status_code = pub_reply.status;
        if !pub_reply.is_ok() {
            res.message = format!(
                "draft updated, but publish failed: {}",
                safe_error(&pub_reply, bearer_token, "publish failed")
            );
            return res;
        }
        res.published = true;
        res.message = "draft updated and published".to_owned();
        return res;
    }

    res.message =
        "draft updated (not published; pass publish = true or call publish_inveniordm_draft)"
            .to_owned();
    res
}

/// Dry-run-by-default draft creation workflow (`POST /api/records`).
pub fn create_inveniordm_draft<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    metadata_json: &str,
    bearer_token: &str,
    apply: bool,
    publish: bool,
) -> MutationResult {
    let mut res = MutationResult::new("create_draft", endpoint, "", apply);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }

    let parsed: Value = match serde_json::from_str::<Value>(metadata_json) {
        Ok(v) if v.is_object() => v,
        Ok(_) => {
            res.message = "metadata_json must be a valid JSON object".to_owned();
            return res;
        }
        Err(e) => {
            res.message = format!("metadata_json must be a valid JSON object: {e}");
            return res;
        }
    };
    let payload = if parsed.get("metadata").is_some_and(Value::is_object) {
        parsed
    } else {
        serde_json::json!({ "metadata": parsed })
    };
    let body = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_owned());
    res.diff_summary = format!("POST /api/records {}", truncate_for_diff(&body, 160));

    if !apply {
        res.message = format!(
            "dry-run: pass apply = true to create draft{}",
            if publish { " and publish" } else { "" }
        );
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let post_req = HttpRequest {
        method: HttpMethod::Post,
        url: format!("{}/api/records", res.endpoint),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: body.into_bytes(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let post_reply = http.send(&post_req);
    res.status_code = post_reply.status;
    if !post_reply.is_ok() {
        res.message = safe_error(&post_reply, bearer_token, "POST /api/records failed");
        return res;
    }
    res.applied = true;
    if let Ok(created) = serde_json::from_str::<Value>(&post_reply.body) {
        if let Some(id) = created.get("id").and_then(Value::as_str) {
            res.record_id = id.to_owned();
        }
    }
    if publish && !res.record_id.is_empty() {
        let pub_res =
            publish_inveniordm_draft(http, &res.endpoint, &res.record_id, bearer_token, true);
        res.status_code = pub_res.status_code;
        res.published = pub_res.published;
        res.message = if pub_res.published {
            "draft created and published".to_owned()
        } else {
            format!("draft created, publish failed: {}", pub_res.message)
        };
        return res;
    }
    res.message = "draft created (not published)".to_owned();
    res
}

/// Dry-run-by-default 3-step InvenioRDM file upload workflow
/// (`POST /draft/files` -> `PUT /content` -> `POST /commit`).
#[allow(clippy::too_many_arguments)]
pub fn upload_inveniordm_file<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    remote_name: &str,
    file_bytes: &[u8],
    bearer_token: &str,
    apply: bool,
    publish: bool,
) -> MutationResult {
    let mut res = MutationResult::new("upload_file", endpoint, record_id, apply);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }
    let key = path_basename(remote_name.trim()).to_owned();
    if res.record_id.is_empty() || key.is_empty() {
        res.message = "record_id and remote_name must not be empty".to_owned();
        return res;
    }
    res.diff_summary = format!(
        "upload {key} ({} bytes) via init -> PUT content -> commit",
        file_bytes.len()
    );

    if !apply {
        res.message = format!(
            "dry-run: pass apply = true to upload file{}",
            if publish { " and publish" } else { "" }
        );
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let unlock = match ensure_edit_draft(http, &res.endpoint, &res.record_id, bearer_token) {
        Ok(u) => {
            res.status_code = u.last_status;
            u
        }
        Err((status, msg)) => {
            res.status_code = status;
            res.message = msg;
            return res;
        }
    };

    let files_url = format!(
        "{}/api/records/{}/draft/files",
        res.endpoint,
        url_encode(&res.record_id)
    );
    let encoded_key = url_encode(&key);

    // 1. Init file entry
    let init_req = HttpRequest {
        method: HttpMethod::Post,
        url: files_url.clone(),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: build_file_init_json(&key).into_bytes(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let init_reply = http.send(&init_req);
    res.status_code = init_reply.status;
    if !init_reply.is_ok() {
        if unlock.created_draft {
            res.draft_discarded = discard_draft(http, &res.endpoint, &res.record_id, bearer_token);
        }
        res.message = format!(
            "file init failed: {}",
            safe_error(&init_reply, bearer_token, "POST /draft/files failed")
        );
        return res;
    }

    // 2. Upload content bytes
    let put_req = HttpRequest {
        method: HttpMethod::Put,
        url: format!("{files_url}/{encoded_key}/content"),
        content_type: Some("application/octet-stream".to_owned()),
        accept: Some("application/json".to_owned()),
        body: file_bytes.to_vec(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let put_reply = http.send(&put_req);
    res.status_code = put_reply.status;
    if !put_reply.is_ok() {
        if unlock.created_draft {
            res.draft_discarded = discard_draft(http, &res.endpoint, &res.record_id, bearer_token);
        }
        res.message = format!(
            "file content PUT failed: {}",
            safe_error(&put_reply, bearer_token, "PUT /content failed")
        );
        return res;
    }

    // 3. Commit upload
    let commit_req = HttpRequest {
        method: HttpMethod::Post,
        url: format!("{files_url}/{encoded_key}/commit"),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: b"{}".to_vec(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let commit_reply = http.send(&commit_req);
    res.status_code = commit_reply.status;
    if !commit_reply.is_ok() {
        if unlock.created_draft {
            res.draft_discarded = discard_draft(http, &res.endpoint, &res.record_id, bearer_token);
        }
        res.message = format!(
            "file commit failed: {}",
            safe_error(&commit_reply, bearer_token, "POST /commit failed")
        );
        return res;
    }
    res.applied = true;

    if publish {
        let pub_res =
            publish_inveniordm_draft(http, &res.endpoint, &res.record_id, bearer_token, true);
        res.status_code = pub_res.status_code;
        res.published = pub_res.published;
        res.message = if pub_res.published {
            "file uploaded and draft published".to_owned()
        } else {
            format!("file uploaded, publish failed: {}", pub_res.message)
        };
        return res;
    }
    res.message = "file uploaded and committed to draft (not published)".to_owned();
    res
}

/// Dry-run-by-default draft publish workflow
/// (`POST /api/records/{id}/draft/actions/publish`).
pub fn publish_inveniordm_draft<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: &str,
    apply: bool,
) -> MutationResult {
    let mut res = MutationResult::new("publish_draft", endpoint, record_id, apply);
    res.diff_summary = format!(
        "POST /api/records/{}/draft/actions/publish (irreversible DOI/file publish)",
        res.record_id
    );
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }
    if res.record_id.is_empty() {
        res.message = "record_id must not be empty".to_owned();
        return res;
    }
    if !apply {
        res.message =
            "dry-run: pass apply = true to publish draft (published DOIs/files are immutable)"
                .to_owned();
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let req = HttpRequest {
        method: HttpMethod::Post,
        url: format!(
            "{}/api/records/{}/draft/actions/publish",
            res.endpoint,
            url_encode(&res.record_id)
        ),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: b"{}".to_vec(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let reply = http.send(&req);
    res.status_code = reply.status;
    if !reply.is_ok() {
        res.message = safe_error(&reply, bearer_token, "publish failed");
        return res;
    }
    res.applied = true;
    res.published = true;
    res.message = "draft published".to_owned();
    res
}

/// Dry-run-by-default draft deletion (`DELETE /api/records/{id}/draft`).
pub fn delete_inveniordm_draft<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: &str,
    apply: bool,
) -> MutationResult {
    let mut res = MutationResult::new("delete_draft", endpoint, record_id, apply);
    res.diff_summary = format!("DELETE /api/records/{}/draft", res.record_id);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }
    if res.record_id.is_empty() {
        res.message = "record_id must not be empty".to_owned();
        return res;
    }
    if !apply {
        res.message = "dry-run: pass apply = true to discard draft".to_owned();
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let req = HttpRequest {
        method: HttpMethod::Delete,
        url: format!(
            "{}/api/records/{}/draft",
            res.endpoint,
            url_encode(&res.record_id)
        ),
        content_type: None,
        accept: Some("application/json".to_owned()),
        body: Vec::new(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let reply = http.send(&req);
    res.status_code = reply.status;
    if !reply.is_ok() {
        res.message = safe_error(&reply, bearer_token, "DELETE /draft failed");
        return res;
    }
    res.applied = true;
    res.draft_discarded = true;
    res.message = "draft deleted".to_owned();
    res
}

/// Dry-run-by-default draft file deletion
/// (`DELETE /api/records/{id}/draft/files/{key}`).
pub fn delete_inveniordm_file<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    remote_name: &str,
    bearer_token: &str,
    apply: bool,
) -> MutationResult {
    let mut res = MutationResult::new("delete_file", endpoint, record_id, apply);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }
    let key = path_basename(remote_name.trim()).to_owned();
    if res.record_id.is_empty() || key.is_empty() {
        res.message = "record_id and remote_name must not be empty".to_owned();
        return res;
    }
    res.diff_summary = format!("DELETE /api/records/{}/draft/files/{key}", res.record_id);
    if !apply {
        res.message = "dry-run: pass apply = true to delete draft file".to_owned();
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let req = HttpRequest {
        method: HttpMethod::Delete,
        url: format!(
            "{}/api/records/{}/draft/files/{}",
            res.endpoint,
            url_encode(&res.record_id),
            url_encode(&key)
        ),
        content_type: None,
        accept: Some("application/json".to_owned()),
        body: Vec::new(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let reply = http.send(&req);
    res.status_code = reply.status;
    if !reply.is_ok() {
        res.message = safe_error(&reply, bearer_token, "DELETE /draft/files failed");
        return res;
    }
    res.applied = true;
    res.message = format!("draft file deleted: {key}");
    res
}

/// Dry-run-by-default new-version draft creation
/// (`POST /api/records/{id}/versions`).
pub fn new_inveniordm_version<T: HttpTransport>(
    http: &mut T,
    endpoint: &str,
    record_id: &str,
    bearer_token: &str,
    apply: bool,
) -> MutationResult {
    let mut res = MutationResult::new("new_version", endpoint, record_id, apply);
    res.diff_summary = format!("POST /api/records/{}/versions", res.record_id);
    if let Err(e) = validate_endpoint_security(&res.endpoint) {
        res.message = match e {
            Error::Security(msg) => msg,
            other => other.to_string(),
        };
        return res;
    }
    if res.record_id.is_empty() {
        res.message = "record_id must not be empty".to_owned();
        return res;
    }
    if !apply {
        res.message = "dry-run: pass apply = true to create a new version draft".to_owned();
        return res;
    }
    if !require_auth_and_security(bearer_token, &mut res) {
        return res;
    }

    let req = HttpRequest {
        method: HttpMethod::Post,
        url: format!(
            "{}/api/records/{}/versions",
            res.endpoint,
            url_encode(&res.record_id)
        ),
        content_type: Some("application/json".to_owned()),
        accept: Some("application/json".to_owned()),
        body: b"{}".to_vec(),
        bearer_token: Some(bearer_token.to_owned()),
    };
    let reply = http.send(&req);
    res.status_code = reply.status;
    if !reply.is_ok() {
        res.message = safe_error(&reply, bearer_token, "POST /versions failed");
        return res;
    }
    res.applied = true;
    if let Ok(created) = serde_json::from_str::<Value>(&reply.body) {
        if let Some(new_id) = created
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            res.record_id = new_id.to_owned();
        }
    }
    res.message = "new version draft created (not published)".to_owned();
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_security_and_helpers() {
        assert_eq!(resolve_endpoint("", false), "https://zenodo.org");
        assert_eq!(resolve_endpoint("", true), "https://sandbox.zenodo.org");
        assert_eq!(
            resolve_endpoint("https://data.caltech.edu/", false),
            "https://data.caltech.edu"
        );
        assert!(validate_endpoint_security("https://zenodo.org").is_ok());
        assert!(validate_endpoint_security("http://127.0.0.1:8080").is_ok());
        assert!(validate_endpoint_security("http://localhost:9000").is_ok());
        assert!(validate_endpoint_security("http://[::1]:9000").is_ok());
        assert!(validate_endpoint_security("http://zenodo.org").is_err());
        assert_eq!(url_encode("a b&c=1"), "a%20b%26c%3D1");
        assert_eq!(path_basename("/tmp/dir/pkg.tar.gz"), "pkg.tar.gz");
        assert_eq!(path_basename("C:\\dir\\pkg.zip"), "pkg.zip");
        assert_eq!(
            redact_secret("err token=SECRET123!", "SECRET123"),
            "err token=[REDACTED]!"
        );
        assert_eq!(build_file_init_json("a.zip"), r#"[{"key":"a.zip"}]"#);
    }
}
