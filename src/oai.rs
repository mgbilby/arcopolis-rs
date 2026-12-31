//! Offline OAI-PMH v2.0 XML streaming reader and payload normalizer.
//!
//! Built on [`quick_xml`] for safe, non-validating streaming tokenization.
//! Normalizes `oai_dc`, `qdc`, `oai_datacite` (including `<payload><resource>`),
//! OpenAIRE `cerif`, and `mods`, while preserving deleted record tombstones and
//! verbatim `raw_metadata_xml`.
//!
//! Unlike [`oai-pmh`](https://crates.io/crates/oai-pmh) (which performs live HTTP
//! harvesting and leaves `<metadata>` unparsed) and
//! [`oai-pmh-rs`](https://crates.io/crates/oai-pmh-rs) (server engine), this
//! module focuses strictly on offline parsing and normalization.

use std::io::{BufRead, Cursor};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::{Error, Result};

/// Maximum single `<record>` XML payload size (64 MiB).
pub const MAX_RECORD_BYTES: usize = 64 * 1024 * 1024;
/// Maximum XML nesting depth per record.
const MAX_XML_DEPTH: usize = 128;

/// Normalized row parsed from one OAI-PMH v2.0 `<record>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OaiRecord {
    pub oai_identifier: String,
    pub datestamp: Option<String>,
    pub set_specs: Vec<String>,
    pub deleted: bool,
    /// One of `oai_dc`, `qdc`, `oai_datacite`, `cerif`, `mods`, or the raw payload local name.
    pub metadata_prefix: Option<String>,
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub description: Option<String>,
    pub subjects: Vec<String>,
    pub identifiers: Vec<String>,
    pub rights: Vec<String>,
    pub raw_metadata_xml: Option<String>,
}

/// Parsed OAI-PMH v2.0 `Identify` response.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OaiIdentify {
    pub repository_name: Option<String>,
    pub base_url: Option<String>,
    pub protocol_version: Option<String>,
    pub admin_emails: Vec<String>,
    pub earliest_datestamp: Option<String>,
    pub deleted_record: Option<String>,
    pub granularity: Option<String>,
    pub compressions: Vec<String>,
    pub raw_xml: String,
}

/// Parsed OAI-PMH v2.0 `<set>` entry from `ListSets`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OaiSet {
    pub set_spec: String,
    pub set_name: Option<String>,
    pub set_description: Option<String>,
}

/// Parsed OAI-PMH v2.0 `<metadataFormat>` entry from `ListMetadataFormats`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OaiMetadataFormat {
    pub metadata_prefix: String,
    pub schema: Option<String>,
    pub metadata_namespace: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct XmlNode {
    name: String,
    local_name: String,
    attributes: Vec<(String, String)>,
    text: String,
    children: Vec<XmlNode>,
}

impl XmlNode {
    fn find_child(&self, local: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.local_name == local)
    }

    fn find_children<'a>(&'a self, local: &str) -> Vec<&'a XmlNode> {
        self.children
            .iter()
            .filter(|c| c.local_name == local)
            .collect()
    }

    fn find_all_by_local<'a>(&'a self, local: &str, out: &mut Vec<&'a XmlNode>) {
        for c in &self.children {
            if c.local_name == local {
                out.push(c);
            }
            c.find_all_by_local(local, out);
        }
    }

    fn attr(&self, attr_local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| local_name(k) == attr_local)
            .map(|(_, v)| v.as_str())
    }

    fn text_content(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn collect_text(&self, out: &mut String) {
        out.push_str(&self.text);
        for c in &self.children {
            c.collect_text(out);
        }
    }
}

fn local_name(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

fn push_unique_non_empty(vec: &mut Vec<String>, raw: &str) {
    let s = raw.trim();
    if !s.is_empty() && !vec.iter().any(|e| e == s) {
        vec.push(s.to_owned());
    }
}

fn decode_entity_ref(name: &str) -> Option<String> {
    match name {
        "lt" => Some("<".to_owned()),
        "gt" => Some(">".to_owned()),
        "amp" => Some("&".to_owned()),
        "quot" => Some("\"".to_owned()),
        "apos" => Some("'".to_owned()),
        "nbsp" => Some(" ".to_owned()),
        s if s.starts_with("#x") || s.starts_with("#X") => u32::from_str_radix(&s[2..], 16)
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        s if s.starts_with('#') => s[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn attrs_from_start(start: &BytesStart<'_>) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for attr in start.attributes() {
        let attr = attr.map_err(|e| Error::Xml(e.to_string()))?;
        let key = attr.key.as_ref().to_owned();
        let val = attr
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|e| Error::Xml(e.to_string()))?
            .into_owned();
        out.push((key, val));
    }
    Ok(out)
}

fn parse_xml_subtree(xml: &str) -> Result<(XmlNode, Option<String>)> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<XmlNode> = vec![XmlNode {
        name: "#root".to_owned(),
        local_name: "#root".to_owned(),
        ..Default::default()
    }];
    let mut raw_metadata_xml: Option<String> = None;
    let mut meta_start_byte: Option<usize> = None;
    let mut meta_depth: usize = 0;

    loop {
        let pos_before = usize::try_from(reader.buffer_position()).unwrap_or(0);
        let event = reader.read_event().map_err(|e| Error::Xml(e.to_string()))?;
        let pos_after = usize::try_from(reader.buffer_position()).unwrap_or(0);

        match event {
            Event::Start(e) => {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(Error::LimitExceeded(
                        "XML nesting depth limit exceeded".to_owned(),
                    ));
                }
                let raw_name = e.name().as_ref().to_owned();
                let ln = local_name(&raw_name).to_owned();
                let attributes = attrs_from_start(&e)?;
                if ln == "metadata" && meta_start_byte.is_none() {
                    meta_start_byte = Some(pos_after);
                    meta_depth = stack.len();
                }
                stack.push(XmlNode {
                    name: raw_name,
                    local_name: ln,
                    attributes,
                    ..Default::default()
                });
            }
            Event::Empty(e) => {
                let raw_name = e.name().as_ref().to_owned();
                let ln = local_name(&raw_name).to_owned();
                let attributes = attrs_from_start(&e)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(XmlNode {
                        name: raw_name,
                        local_name: ln,
                        attributes,
                        ..Default::default()
                    });
                }
            }
            Event::End(e) => {
                let end_name = e.name();
                let close_ln = local_name(end_name.as_ref());
                if let Some(node) = stack.pop() {
                    if stack.len() == meta_depth && close_ln == "metadata" {
                        if let Some(start_b) = meta_start_byte.take() {
                            if start_b <= pos_before {
                                let inner = xml[start_b..pos_before].trim();
                                if !inner.is_empty() {
                                    raw_metadata_xml = Some(inner.to_owned());
                                }
                            }
                        }
                    }
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        return Ok((node, raw_metadata_xml));
                    }
                }
            }
            Event::Text(e) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(e.as_ref());
                }
            }
            Event::CData(e) => {
                if let Some(cur) = stack.last_mut() {
                    cur.text.push_str(e.as_ref());
                }
            }
            Event::GeneralRef(e) => {
                let name = e.as_ref();
                if let Some(cur) = stack.last_mut() {
                    if let Some(decoded) = decode_entity_ref(name) {
                        cur.text.push_str(&decoded);
                    } else {
                        cur.text.push('&');
                        cur.text.push_str(name);
                        cur.text.push(';');
                    }
                }
            }
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }

    Ok((
        stack.into_iter().next().unwrap_or_default(),
        raw_metadata_xml,
    ))
}

fn parse_dublin_core(dc: &XmlNode, out: &mut OaiRecord, is_qdc: bool) {
    out.metadata_prefix = Some(if is_qdc { "qdc" } else { "oai_dc" }.to_owned());
    for c in &dc.children {
        let val = c.text_content();
        let val = val.trim();
        if val.is_empty() {
            continue;
        }
        match c.local_name.as_str() {
            "title" => {
                if out.title.is_none() {
                    out.title = Some(val.to_owned());
                }
            }
            "alternative" if is_qdc => {
                if out.title.is_none() {
                    out.title = Some(val.to_owned());
                }
            }
            "creator" => push_unique_non_empty(&mut out.creators, val),
            "description" => {
                if out.description.is_none() {
                    out.description = Some(val.to_owned());
                }
            }
            "abstract" if is_qdc => {
                if out.description.is_none() {
                    out.description = Some(val.to_owned());
                }
            }
            "subject" => push_unique_non_empty(&mut out.subjects, val),
            "identifier" => push_unique_non_empty(&mut out.identifiers, val),
            "rights" => push_unique_non_empty(&mut out.rights, val),
            "license" if is_qdc => push_unique_non_empty(&mut out.rights, val),
            _ => {}
        }
    }
    if is_qdc && out.creators.is_empty() {
        for c in dc.find_children("contributor") {
            push_unique_non_empty(&mut out.creators, &c.text_content());
        }
    }
}

fn parse_datacite(node: &XmlNode, out: &mut OaiRecord) {
    out.metadata_prefix = Some("oai_datacite".to_owned());
    let res = if node.local_name == "oai_datacite" {
        node.find_child("payload")
            .and_then(|p| p.find_child("resource"))
            .or_else(|| node.find_child("resource"))
            .unwrap_or(node)
    } else {
        node
    };

    if let Some(ident) = res.find_child("identifier") {
        let val = ident.text_content();
        let val = val.trim();
        if !val.is_empty() {
            let is_doi = ident
                .attr("identifierType")
                .is_some_and(|t| t.eq_ignore_ascii_case("doi"));
            if is_doi && !val.contains("doi.org/") && val.starts_with("10.") {
                push_unique_non_empty(&mut out.identifiers, &format!("https://doi.org/{val}"));
            } else {
                push_unique_non_empty(&mut out.identifiers, val);
            }
        }
    }
    if let Some(alts) = res.find_child("alternateIdentifiers") {
        for alt in alts.find_children("alternateIdentifier") {
            push_unique_non_empty(&mut out.identifiers, &alt.text_content());
        }
    }
    if let Some(titles) = res.find_child("titles") {
        let mut fallback = None;
        for t in titles.find_children("title") {
            let val = t.text_content();
            let val = val.trim();
            if val.is_empty() {
                continue;
            }
            if t.attr("titleType").is_none_or(str::is_empty) {
                out.title = Some(val.to_owned());
                break;
            }
            if fallback.is_none() {
                fallback = Some(val.to_owned());
            }
        }
        if out.title.is_none() {
            out.title = fallback;
        }
    }
    if let Some(creators) = res.find_child("creators") {
        for cr in creators.find_children("creator") {
            if let Some(cn) = cr.find_child("creatorName") {
                push_unique_non_empty(&mut out.creators, &cn.text_content());
            }
        }
    }
    if let Some(descs) = res.find_child("descriptions") {
        let mut fallback = None;
        for d in descs.find_children("description") {
            let val = d.text_content();
            let val = val.trim();
            if val.is_empty() {
                continue;
            }
            if d.attr("descriptionType")
                .is_some_and(|t| t.eq_ignore_ascii_case("abstract"))
            {
                out.description = Some(val.to_owned());
                break;
            }
            if fallback.is_none() {
                fallback = Some(val.to_owned());
            }
        }
        if out.description.is_none() {
            out.description = fallback;
        }
    }
    if let Some(subjects) = res.find_child("subjects") {
        for s in subjects.find_children("subject") {
            push_unique_non_empty(&mut out.subjects, &s.text_content());
        }
    }
    if let Some(rights_list) = res.find_child("rightsList") {
        for r in rights_list.find_children("rights") {
            if let Some(uri) = r.attr("rightsURI").map(str::trim).filter(|u| !u.is_empty()) {
                push_unique_non_empty(&mut out.rights, uri);
            } else {
                push_unique_non_empty(&mut out.rights, &r.text_content());
            }
        }
    }
}

fn parse_cerif(node: &XmlNode, out: &mut OaiRecord) {
    out.metadata_prefix = Some("cerif".to_owned());
    let entity = if node.local_name.eq_ignore_ascii_case("cerif") {
        ["Publication", "Product", "Dataset", "Software", "Patent"]
            .into_iter()
            .find_map(|wrapper| node.find_child(wrapper))
            .unwrap_or(node)
    } else {
        node
    };
    out.title = entity
        .find_child("Title")
        .or_else(|| entity.find_child("title"))
        .map(|n| n.text_content().trim().to_owned())
        .filter(|s| !s.is_empty());

    let mut person_names = Vec::new();
    entity.find_all_by_local("PersonName", &mut person_names);
    for pn in person_names {
        push_unique_non_empty(&mut out.creators, &pn.text_content());
    }
    if out.creators.is_empty() {
        let mut creators = Vec::new();
        entity.find_all_by_local("Creator", &mut creators);
        for cr in creators {
            if let Some(dn) = cr.find_child("DisplayName") {
                push_unique_non_empty(&mut out.creators, &dn.text_content());
            } else {
                push_unique_non_empty(&mut out.creators, &cr.text_content());
            }
        }
    }
    out.description = entity
        .find_child("Abstract")
        .or_else(|| entity.find_child("Description"))
        .map(|n| n.text_content().trim().to_owned())
        .filter(|s| !s.is_empty());

    for tag in ["Keyword", "Subject"] {
        let mut nodes = Vec::new();
        entity.find_all_by_local(tag, &mut nodes);
        for n in nodes {
            push_unique_non_empty(&mut out.subjects, &n.text_content());
        }
    }
    for tag in ["DOI", "URL", "URI", "Handle", "Identifier"] {
        let mut nodes = Vec::new();
        entity.find_all_by_local(tag, &mut nodes);
        for n in nodes {
            push_unique_non_empty(&mut out.identifiers, &n.text_content());
        }
    }
    for tag in ["License", "Access", "Rights"] {
        let mut nodes = Vec::new();
        entity.find_all_by_local(tag, &mut nodes);
        for n in nodes {
            let txt = n.text_content();
            let txt = txt.trim();
            if !txt.is_empty() {
                push_unique_non_empty(&mut out.rights, txt);
            } else if let Some(scheme) = n.attr("scheme") {
                push_unique_non_empty(&mut out.rights, scheme);
            }
        }
    }
}

fn parse_mods(mods: &XmlNode, out: &mut OaiRecord) {
    out.metadata_prefix = Some("mods".to_owned());
    if let Some(ti) = mods.find_child("titleInfo") {
        let main = ti
            .find_child("title")
            .map(|n| n.text_content().trim().to_owned())
            .unwrap_or_default();
        let sub = ti
            .find_child("subTitle")
            .map(|n| n.text_content().trim().to_owned())
            .unwrap_or_default();
        out.title = match (main.is_empty(), sub.is_empty()) {
            (false, false) => Some(format!("{main}: {sub}")),
            (false, true) => Some(main),
            _ => None,
        };
    }

    let mut all_names = Vec::new();
    for name in mods.find_children("name") {
        let mut assembled = String::new();
        let mut family = String::new();
        let mut given = String::new();
        for np in name.find_children("namePart") {
            let t = np.attr("type").unwrap_or("").to_ascii_lowercase();
            let val = np.text_content();
            let val = val.trim();
            if val.is_empty() {
                continue;
            }
            match t.as_str() {
                "family" => family = val.to_owned(),
                "given" => given = val.to_owned(),
                "date" => {}
                _ => {
                    if !assembled.is_empty() {
                        assembled.push(' ');
                    }
                    assembled.push_str(val);
                }
            }
        }
        if assembled.is_empty() {
            assembled = match (family.is_empty(), given.is_empty()) {
                (false, false) => format!("{family}, {given}"),
                (false, true) => family,
                _ => given,
            };
        }
        if assembled.is_empty() {
            continue;
        }
        let is_creator = name.find_child("role").is_some_and(|role| {
            role.find_children("roleTerm").iter().any(|rt| {
                matches!(
                    rt.text_content().trim().to_ascii_lowercase().as_str(),
                    "creator" | "cre" | "author" | "aut"
                )
            })
        });
        if is_creator {
            push_unique_non_empty(&mut out.creators, &assembled);
        }
        push_unique_non_empty(&mut all_names, &assembled);
    }
    if out.creators.is_empty() {
        out.creators = all_names;
    }

    out.description = mods
        .find_child("abstract")
        .map(|n| n.text_content().trim().to_owned())
        .filter(|s| !s.is_empty());

    for subj in mods.find_children("subject") {
        let topics = subj.find_children("topic");
        if topics.is_empty() {
            push_unique_non_empty(&mut out.subjects, &subj.text_content());
        } else {
            for tp in topics {
                push_unique_non_empty(&mut out.subjects, &tp.text_content());
            }
        }
    }
    for id_node in mods.find_children("identifier") {
        let val = id_node.text_content();
        let val = val.trim();
        if !val.is_empty() {
            let is_doi = id_node
                .attr("type")
                .is_some_and(|t| t.eq_ignore_ascii_case("doi"));
            if is_doi && !val.contains("doi.org/") && val.starts_with("10.") {
                push_unique_non_empty(&mut out.identifiers, &format!("https://doi.org/{val}"));
            } else {
                push_unique_non_empty(&mut out.identifiers, val);
            }
        }
    }
    for ac in mods.find_children("accessCondition") {
        if let Some(href) = ac.attr("href").map(str::trim).filter(|h| !h.is_empty()) {
            push_unique_non_empty(&mut out.rights, href);
        } else {
            push_unique_non_empty(&mut out.rights, &ac.text_content());
        }
    }
}

/// Parse a single OAI-PMH `<record>...</record>` XML snippet into an [`OaiRecord`].
pub fn parse_oai_record_xml(record_xml: &str) -> Result<OaiRecord> {
    let (root, raw_metadata_xml) = parse_xml_subtree(record_xml)?;
    let rec = root
        .find_child("record")
        .ok_or_else(|| Error::Xml("missing <record> element".to_owned()))?;

    let mut out = OaiRecord::default();
    if let Some(hdr) = rec.find_child("header") {
        out.deleted = hdr
            .attr("status")
            .is_some_and(|s| s.eq_ignore_ascii_case("deleted"));
        if let Some(id_node) = hdr.find_child("identifier") {
            out.oai_identifier = id_node.text_content().trim().to_owned();
        }
        out.datestamp = hdr
            .find_child("datestamp")
            .map(|d| d.text_content().trim().to_owned())
            .filter(|s| !s.is_empty());
        for ss in hdr.find_children("setSpec") {
            push_unique_non_empty(&mut out.set_specs, &ss.text_content());
        }
    }

    let Some(meta) = rec.find_child("metadata") else {
        return Ok(out);
    };
    let Some(payload) = meta.children.first() else {
        return Ok(out);
    };
    out.raw_metadata_xml = raw_metadata_xml;

    let ln = payload.local_name.to_ascii_lowercase();
    let raw_name = payload.name.to_ascii_lowercase();
    if ln == "qualifieddc" || ln == "qdc" || raw_name.starts_with("qdc:") {
        parse_dublin_core(payload, &mut out, true);
    } else if ln == "dc" || raw_name.starts_with("oai_dc:") {
        parse_dublin_core(payload, &mut out, false);
    } else if ln == "oai_datacite" || ln == "resource" {
        parse_datacite(payload, &mut out);
    } else if matches!(
        ln.as_str(),
        "cerif" | "publication" | "product" | "dataset" | "software"
    ) {
        parse_cerif(payload, &mut out);
    } else if ln == "mods" {
        parse_mods(payload, &mut out);
    } else {
        out.metadata_prefix = Some(payload.local_name.clone());
    }

    Ok(out)
}

/// Streaming iterator over `<record>` elements in any [`BufRead`] OAI-PMH v2.0 XML source.
///
/// Uses constant memory proportional to the largest single `<record>` element
/// (capped at [`MAX_RECORD_BYTES`]).
pub struct OaiRecordReader<R: BufRead> {
    inner: Reader<R>,
    buf: Vec<u8>,
    remaining: Option<usize>,
}

impl<R: BufRead> OaiRecordReader<R> {
    pub fn new(reader: R) -> Self {
        let inner = Reader::from_reader(reader);
        Self {
            inner,
            buf: Vec::with_capacity(4096),
            remaining: None,
        }
    }

    /// Cap the number of records emitted by this reader.
    pub fn with_max_records(mut self, max_records: usize) -> Self {
        self.remaining = Some(max_records);
        self
    }

    fn read_next_record_xml(&mut self) -> Result<Option<String>> {
        let mut depth: usize = 0;
        let mut rec_bytes: Vec<u8> = Vec::new();
        let mut in_record = false;

        loop {
            self.buf.clear();
            let event = self
                .inner
                .read_event_into(&mut self.buf)
                .map_err(|e| Error::Xml(e.to_string()))?;
            match event {
                Event::Start(e) => {
                    let is_rec = local_name(e.name().as_ref()) == "record";
                    if !in_record && is_rec {
                        in_record = true;
                        depth = 1;
                        rec_bytes.clear();
                        write_start_tag(&mut rec_bytes, &e, false);
                    } else if in_record {
                        if is_rec {
                            depth += 1;
                        }
                        write_start_tag(&mut rec_bytes, &e, false);
                    }
                }
                Event::Empty(e) => {
                    if in_record {
                        write_start_tag(&mut rec_bytes, &e, true);
                    }
                }
                Event::End(e) => {
                    if in_record {
                        rec_bytes.push_str_bytes(b"</");
                        rec_bytes.extend_from_slice(e.name().as_ref().as_bytes());
                        rec_bytes.push(b'>');
                        let is_rec = local_name(e.name().as_ref()) == "record";
                        if is_rec {
                            depth -= 1;
                            if depth == 0 {
                                let xml = String::from_utf8_lossy(&rec_bytes).into_owned();
                                return Ok(Some(xml));
                            }
                        }
                    }
                }
                Event::Text(e) => {
                    if in_record {
                        rec_bytes.extend_from_slice(e.as_ref().as_bytes());
                    }
                }
                Event::CData(e) => {
                    if in_record {
                        rec_bytes.push_str_bytes(b"<![CDATA[");
                        rec_bytes.extend_from_slice(e.as_ref().as_bytes());
                        rec_bytes.push_str_bytes(b"]]>");
                    }
                }
                Event::GeneralRef(e) => {
                    if in_record {
                        rec_bytes.push(b'&');
                        rec_bytes.extend_from_slice(e.as_ref().as_bytes());
                        rec_bytes.push(b';');
                    }
                }
                Event::Eof => return Ok(None),
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
            }
            if in_record && rec_bytes.len() > MAX_RECORD_BYTES {
                return Err(Error::LimitExceeded(
                    "OAI-PMH <record> exceeds 64 MiB limit".to_owned(),
                ));
            }
        }
    }
}

trait PushBytes {
    fn push_str_bytes(&mut self, bytes: &[u8]);
}

impl PushBytes for Vec<u8> {
    fn push_str_bytes(&mut self, bytes: &[u8]) {
        self.extend_from_slice(bytes);
    }
}

fn write_start_tag(out: &mut Vec<u8>, e: &BytesStart<'_>, empty: bool) {
    out.push(b'<');
    out.extend_from_slice(e.as_ref().as_bytes());
    if empty {
        out.extend_from_slice(b"/>");
    } else {
        out.push(b'>');
    }
}

impl<R: BufRead> Iterator for OaiRecordReader<R> {
    type Item = Result<OaiRecord>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(rem) = self.remaining.as_mut() {
            if *rem == 0 {
                return None;
            }
            *rem -= 1;
        }
        match self.read_next_record_xml() {
            Ok(Some(xml)) => Some(parse_oai_record_xml(&xml)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

/// Parse all `<record>` elements from an OAI-PMH v2.0 XML document string.
pub fn parse_oai_document_xml(xml_text: &str) -> Result<Vec<OaiRecord>> {
    OaiRecordReader::new(Cursor::new(xml_text.as_bytes())).collect()
}

/// Detect an OAI-PMH `<error code="...">message</error>` element.
pub fn extract_oai_error(xml_text: &str) -> Option<(String, String)> {
    let (root, _) = parse_xml_subtree(xml_text).ok()?;
    let mut errs = Vec::new();
    root.find_all_by_local("error", &mut errs);
    let first = errs.first()?;
    let code = first.attr("code").unwrap_or("").trim().to_owned();
    let msg = first.text_content().trim().to_owned();
    Some((code, msg))
}

/// Extract `<resumptionToken>` text from an OAI-PMH `ListRecords` or `ListSets`
/// XML page. Returns `None` when absent or empty (end of harvest).
pub fn extract_oai_resumption_token(xml_text: &str) -> Option<String> {
    let (root, _) = parse_xml_subtree(xml_text).ok()?;
    let mut tokens = Vec::new();
    root.find_all_by_local("resumptionToken", &mut tokens);
    let first = tokens.first()?;
    let tok = first.text_content().trim().to_owned();
    if tok.is_empty() { None } else { Some(tok) }
}

/// Parse an OAI-PMH v2.0 `Identify` XML response.
pub fn parse_oai_identify_xml(xml_text: &str) -> Result<OaiIdentify> {
    if let Some((code, msg)) = extract_oai_error(xml_text) {
        return Err(Error::Protocol(format!("OAI-PMH error ({code}): {msg}")));
    }
    let (root, _) = parse_xml_subtree(xml_text)?;
    let mut nodes = Vec::new();
    root.find_all_by_local("Identify", &mut nodes);
    let id = nodes
        .first()
        .ok_or_else(|| Error::Xml("missing <Identify> element".to_owned()))?;

    let mut out = OaiIdentify {
        repository_name: id
            .find_child("repositoryName")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        base_url: id
            .find_child("baseURL")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        protocol_version: id
            .find_child("protocolVersion")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        earliest_datestamp: id
            .find_child("earliestDatestamp")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        deleted_record: id
            .find_child("deletedRecord")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        granularity: id
            .find_child("granularity")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|s| !s.is_empty()),
        raw_xml: xml_text.trim().to_owned(),
        ..Default::default()
    };
    for n in id.find_children("adminEmail") {
        push_unique_non_empty(&mut out.admin_emails, &n.text_content());
    }
    for n in id.find_children("compression") {
        push_unique_non_empty(&mut out.compressions, &n.text_content());
    }
    Ok(out)
}

/// Parse an OAI-PMH v2.0 `ListSets` XML response.
pub fn parse_oai_sets_xml(xml_text: &str) -> Result<Vec<OaiSet>> {
    let (root, _) = parse_xml_subtree(xml_text)?;
    let mut sets = Vec::new();
    root.find_all_by_local("set", &mut sets);
    let mut out = Vec::new();
    for s in sets {
        let set_spec = s
            .find_child("setSpec")
            .map(|n| n.text_content().trim().to_owned())
            .unwrap_or_default();
        let set_name = s
            .find_child("setName")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|v| !v.is_empty());
        let set_description = s
            .find_child("setDescription")
            .map(|n| n.text_content().trim().to_owned())
            .filter(|v| !v.is_empty());
        if !set_spec.is_empty() || set_name.is_some() {
            out.push(OaiSet {
                set_spec,
                set_name,
                set_description,
            });
        }
    }
    Ok(out)
}

/// Parse an OAI-PMH v2.0 `ListMetadataFormats` XML response.
pub fn parse_oai_metadata_formats_xml(xml_text: &str) -> Result<Vec<OaiMetadataFormat>> {
    let (root, _) = parse_xml_subtree(xml_text)?;
    let mut fmts = Vec::new();
    root.find_all_by_local("metadataFormat", &mut fmts);
    let mut out = Vec::new();
    for f in fmts {
        let metadata_prefix = f
            .find_child("metadataPrefix")
            .map(|n| n.text_content().trim().to_owned())
            .unwrap_or_default();
        if metadata_prefix.is_empty() {
            continue;
        }
        out.push(OaiMetadataFormat {
            metadata_prefix,
            schema: f
                .find_child("schema")
                .map(|n| n.text_content().trim().to_owned())
                .filter(|v| !v.is_empty()),
            metadata_namespace: f
                .find_child("metadataNamespace")
                .map(|n| n.text_content().trim().to_owned())
                .filter(|v| !v.is_empty()),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_cerif_and_verbs() {
        let cerif = "<record><header><identifier>oai:c:1</identifier><datestamp>2026-01-01</datestamp></header>\
            <metadata><CERIF><Publication><Title>Nested CERIF</Title><Abstract>Abs</Abstract></Publication></CERIF></metadata></record>";
        let rec = parse_oai_record_xml(cerif).unwrap();
        assert_eq!(rec.metadata_prefix.as_deref(), Some("cerif"));
        assert_eq!(rec.title.as_deref(), Some("Nested CERIF"));
        assert_eq!(rec.description.as_deref(), Some("Abs"));

        assert_eq!(
            extract_oai_error(r#"<OAI-PMH><error code="noRecordsMatch">None</error></OAI-PMH>"#),
            Some(("noRecordsMatch".to_owned(), "None".to_owned()))
        );
        assert_eq!(
            extract_oai_resumption_token(
                r#"<OAI-PMH><ListRecords><resumptionToken>tok-2</resumptionToken></ListRecords></OAI-PMH>"#
            )
            .as_deref(),
            Some("tok-2")
        );
    }
}
