//! Parity integration suite verifying `arcopolis` (Rust) against all 13 shared
//! synthetic fixtures copied into `tests/data/` from `duckdb-arcopolis`, plus
//! full parity checks for OAI-PMH verbs, 12-table InvenioRDM + legacy Zenodo,
//! Phase 2 platforms (Figshare, Dataverse, Dryad, OSF), manifests, SPDX
//! normalization, and transport-agnostic online query/write workflows.

use std::fs;
use std::io::Cursor;

use arcopolis::audit::{is_valid_spdx_id, normalize_spdx, validate_spdx_expression};
use arcopolis::drift::{audit_inveniordm_deposit, compare_manifest_licenses};
use arcopolis::inveniordm::parse_inveniordm_str;
use arcopolis::manifests::{parse_citation_cff, parse_codemeta_json, parse_zenodo_json};
use arcopolis::oai::{
    OaiRecordReader, extract_oai_error, extract_oai_resumption_token, parse_oai_document_xml,
    parse_oai_identify_xml, parse_oai_metadata_formats_xml, parse_oai_record_xml,
    parse_oai_sets_xml,
};
use arcopolis::online::{
    HttpMethod, HttpReply, HttpRequest, InvenioSearchOptions, OaiHarvestOptions,
    build_file_init_json, create_inveniordm_draft, delete_inveniordm_draft, delete_inveniordm_file,
    fetch_inveniordm_record, fetch_oai_identify, fetch_oai_metadata_formats, fetch_oai_sets,
    harvest_oai_pages, merge_inveniordm_metadata, new_inveniordm_version, path_basename,
    publish_inveniordm_draft, redact_secret, resolve_endpoint, search_inveniordm_records,
    search_inveniordm_user_records, update_inveniordm_metadata, upload_inveniordm_file, url_encode,
    validate_endpoint_security,
};
use arcopolis::platforms::{
    parse_dataverse_str, parse_dryad_str, parse_figshare_str, parse_osf_str,
};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed reading {path}: {e}"))
}

#[test]
fn audit_spdx_matches_cpp() {
    assert_eq!(normalize_spdx("mit-license").as_deref(), Some("MIT"));
    assert_eq!(normalize_spdx("MIT License").as_deref(), Some("MIT"));
    assert_eq!(normalize_spdx("MIT-0").as_deref(), Some("MIT-0"));
    assert_eq!(
        normalize_spdx("bsd-3-clause").as_deref(),
        Some("BSD-3-Clause")
    );
    assert_eq!(
        normalize_spdx("https://spdx.org/licenses/BSD-3-Clause").as_deref(),
        Some("BSD-3-Clause")
    );
    assert_eq!(
        normalize_spdx("https://creativecommons.org/licenses/by/4.0/").as_deref(),
        Some("CC-BY-4.0")
    );
    assert_eq!(
        normalize_spdx("https://creativecommons.org/licenses/by-nc/3.0/").as_deref(),
        Some("CC-BY-NC-3.0")
    );
    assert_eq!(
        normalize_spdx("https://creativecommons.org/publicdomain/zero/1.0/").as_deref(),
        Some("CC0-1.0")
    );
    assert_eq!(normalize_spdx("odc-by-1.0").as_deref(), Some("ODC-By-1.0"));
    assert_eq!(
        normalize_spdx("Apache License 2.0").as_deref(),
        Some("Apache-2.0")
    );
    assert_eq!(normalize_spdx("   "), None);
    assert_eq!(
        normalize_spdx("Custom-Proprietary-1.0").as_deref(),
        Some("Custom-Proprietary-1.0")
    );

    assert!(is_valid_spdx_id("MIT"));
    assert!(is_valid_spdx_id("CC-BY-4.0"));
    assert!(!is_valid_spdx_id("MIT License"));
    assert!(validate_spdx_expression("MIT OR Apache-2.0"));
}

#[test]
fn oai_pmh_sample_all_five_schemas_and_verbs() {
    let xml = fixture("oai_pmh_sample.xml");
    let recs: Vec<_> = OaiRecordReader::new(Cursor::new(xml.as_bytes()))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].oai_identifier, "oai:zenodo.org:25806930");
    assert!(!recs[0].deleted);
    assert_eq!(recs[0].metadata_prefix.as_deref(), Some("oai_dc"));
    assert_eq!(recs[0].set_specs.len(), 2);
    assert_eq!(
        recs[0].title.as_deref(),
        Some("mgbilby/REFINErs: REFINErs v0.2.0")
    );
    assert_eq!(recs[0].creators, vec!["Bilby, Mark G."]);
    assert_eq!(recs[0].subjects.len(), 2);
    assert!(recs[1].deleted);
    assert_eq!(recs[1].oai_identifier, "oai:zenodo.org:99999999");

    let capped: Vec<_> = OaiRecordReader::new(Cursor::new(xml.as_bytes()))
        .with_max_records(1)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(capped.len(), 1);

    let schemas = parse_oai_document_xml(&fixture("oai_pmh_schemas.xml")).unwrap();
    assert_eq!(schemas.len(), 4);
    assert_eq!(schemas[0].metadata_prefix.as_deref(), Some("qdc"));
    assert_eq!(
        schemas[0].title.as_deref(),
        Some("Qualified DC Example & Study")
    );
    assert_eq!(
        schemas[0].description.as_deref(),
        Some("An abstract inside CDATA with <tags>.")
    );
    assert_eq!(schemas[1].metadata_prefix.as_deref(), Some("oai_datacite"));
    assert_eq!(schemas[1].title.as_deref(), Some("DataCite Main Title"));
    assert_eq!(
        schemas[1].description.as_deref(),
        Some("Preferred abstract text.")
    );
    assert_eq!(
        schemas[1].identifiers[0],
        "https://doi.org/10.5555/example.42"
    );
    assert_eq!(schemas[2].metadata_prefix.as_deref(), Some("cerif"));
    assert_eq!(schemas[2].creators, vec!["Turing, Alan"]);
    assert_eq!(schemas[3].metadata_prefix.as_deref(), Some("mods"));
    assert_eq!(
        schemas[3].title.as_deref(),
        Some("MODS Primary Title: Subtitle Here")
    );
    assert_eq!(schemas[3].creators, vec!["Knuth, Donald"]);
    assert_eq!(schemas[3].rights[0], "https://spdx.org/licenses/Apache-2.0");

    // Nested CERIF wrapper
    let cerif_xml = "<record><header><identifier>oai:c:1</identifier><datestamp>2026-01-01</datestamp></header>\
        <metadata><CERIF><Publication><Title>Nested CERIF</Title><Abstract>Abs</Abstract></Publication></CERIF></metadata></record>";
    let cr = parse_oai_record_xml(cerif_xml).unwrap();
    assert_eq!(cr.metadata_prefix.as_deref(), Some("cerif"));
    assert_eq!(cr.title.as_deref(), Some("Nested CERIF"));
    assert_eq!(cr.description.as_deref(), Some("Abs"));

    // OAI verbs + error + resumptionToken
    assert_eq!(
        extract_oai_error(r#"<OAI-PMH><error code="noRecordsMatch">None</error></OAI-PMH>"#),
        Some(("noRecordsMatch".to_owned(), "None".to_owned()))
    );
    assert_eq!(
        extract_oai_resumption_token(
            r#"<OAI-PMH><ListRecords><resumptionToken completeListSize="2">tok-2</resumptionToken></ListRecords></OAI-PMH>"#
        )
        .as_deref(),
        Some("tok-2")
    );
    let ident = parse_oai_identify_xml(
        "<OAI-PMH><Identify><repositoryName>Repo</repositoryName><baseURL>https://example.org/oai</baseURL>\
         <protocolVersion>2.0</protocolVersion><adminEmail>a@example.org</adminEmail></Identify></OAI-PMH>",
    )
    .unwrap();
    assert_eq!(ident.repository_name.as_deref(), Some("Repo"));
    assert_eq!(ident.admin_emails, vec!["a@example.org"]);

    let sets = parse_oai_sets_xml(
        "<OAI-PMH><ListSets><set><setSpec>open</setSpec><setName>Open</setName></set></ListSets></OAI-PMH>",
    )
    .unwrap();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].set_spec, "open");

    let fmts = parse_oai_metadata_formats_xml(
        "<OAI-PMH><ListMetadataFormats><metadataFormat><metadataPrefix>oai_dc</metadataPrefix>\
         <schema>http://example.org/dc.xsd</schema></metadataFormat></ListMetadataFormats></OAI-PMH>",
    )
    .unwrap();
    assert_eq!(fmts.len(), 1);
    assert_eq!(fmts[0].metadata_prefix, "oai_dc");
}

#[test]
fn inveniordm_all_12_tables_and_legacy_zenodo() {
    let bundle = parse_inveniordm_str(&fixture("inveniordm_sample.json"), None).unwrap();
    assert_eq!(bundle.records.len(), 2);
    assert_eq!(
        bundle.records[0].concept_doi.as_deref(),
        Some("10.5281/zenodo.25806929")
    );
    assert!(bundle.records[0].copyright.is_none());
    assert_eq!(
        bundle.records[0].source_url.as_deref(),
        Some("https://github.com/mgbilby/REFINErs/tree/v0.2.0")
    );
    assert_eq!(
        bundle.records[1].copyright.as_deref(),
        Some("Copyright (c) 2026 Mark G. Bilby")
    );
    assert_eq!(bundle.creators.len(), 2);
    assert_eq!(bundle.creators[1].isni.as_deref(), Some("0000000434971817"));
    assert_eq!(bundle.creators[1].affiliation_rors, vec!["000000000"]);
    assert_eq!(bundle.rights.len(), 3);
    assert_eq!(bundle.funding.len(), 1);
    assert_eq!(bundle.funding[0].award_number.as_deref(), Some("AW-42"));
    assert_eq!(bundle.files.len(), 2);
    assert!(bundle.files[0].is_default_preview);
    assert_eq!(bundle.files[0].size_bytes, Some(1024));

    let ext = parse_inveniordm_str(&fixture("inveniordm_extended.json"), None).unwrap();
    assert_eq!(ext.records.len(), 1);
    assert_eq!(ext.creators.len(), 2);
    assert_eq!(ext.creators[1].role_kind, "contributor");
    assert_eq!(
        ext.creators[1].contributor_type.as_deref(),
        Some("datacurator")
    );
    assert_eq!(ext.rights.len(), 1);
    assert!(ext.rights[0].is_custom);
    assert_eq!(ext.files.len(), 2);
    assert_eq!(ext.files[0].filename, "data.csv");
    assert_eq!(ext.files[1].filename, "README.txt");
    assert_eq!(
        ext.records[0].source_url.as_deref(),
        Some("https://github.com/example/extended")
    );
    assert!(
        ext.records[0]
            .custom_fields
            .as_deref()
            .unwrap()
            .contains("code:codeRepository")
    );

    // Full 12-table fixture + legacy Zenodo deposition fallback + multi-ID funding
    let full = parse_inveniordm_str(&fixture("inveniordm_full.json"), None).unwrap();
    assert_eq!(full.records.len(), 2);
    assert_eq!(full.subjects.len(), 2);
    assert_eq!(full.subjects[1].scheme.as_deref(), Some("custom"));
    assert_eq!(full.dates.len(), 1);
    assert_eq!(full.dates[0].date_type.as_deref(), Some("collected"));
    assert_eq!(full.communities.len(), 2);
    assert!(full.communities[0].is_default);
    assert_eq!(full.communities[0].slug.as_deref(), Some("open-infra"));
    assert_eq!(full.communities[1].community_id, "comm-2");
    assert_eq!(full.locations.len(), 1);
    assert_eq!(full.locations[0].place.as_deref(), Some("Lawrence, Kansas"));
    assert_eq!(full.locations[0].lat, Some(38.9717));
    assert_eq!(full.locations[0].lon, Some(-95.2353));
    assert_eq!(full.references.len(), 1);
    assert_eq!(
        full.references[0].identifier.as_deref(),
        Some("10.5555/ref.1")
    );
    assert_eq!(full.identifiers.len(), 1);
    assert_eq!(full.identifiers[0].scheme.as_deref(), Some("ark"));
    // Multi-identifier funding emits 2 rows for 2 award identifiers
    assert_eq!(full.funding.len(), 2);
    assert_eq!(
        full.funding[0].award_identifier.as_deref(),
        Some("https://nsf.gov/award/123456")
    );
    assert_eq!(
        full.funding[1].award_identifier.as_deref(),
        Some("10.5555/award.123456")
    );

    // Legacy Zenodo record (2nd line in inveniordm_full.json)
    assert_eq!(full.records[1].record_id, "88000001");
    assert_eq!(full.records[1].concept_id.as_deref(), Some("88000000"));
    assert_eq!(
        full.records[1].concept_doi.as_deref(),
        Some("10.5281/zenodo.88000000")
    );
    assert_eq!(
        full.records[1].doi.as_deref(),
        Some("10.5281/zenodo.88000001")
    );
    assert_eq!(full.creators.len(), 1);
    assert_eq!(full.creators[0].name.as_deref(), Some("Hopper, Grace"));
    assert_eq!(
        full.creators[0].orcid.as_deref(),
        Some("0000-0001-2345-6789")
    );
    assert_eq!(full.creators[0].affiliation_names, vec!["US Navy"]);
    assert_eq!(full.rights.len(), 1);
    assert_eq!(full.rights[0].license_id.as_deref(), Some("mit"));
    assert_eq!(full.files.len(), 1);
    assert_eq!(full.files[0].filename, "legacy.zip");
    assert_eq!(full.files[0].size_bytes, Some(512));
}

#[test]
fn platforms_figshare_dataverse_dryad_osf() {
    let fig = parse_figshare_str(&fixture("figshare_sample.json"), None).unwrap();
    assert_eq!(fig.articles.len(), 1);
    assert_eq!(fig.articles[0].article_id, "1234567");
    assert_eq!(fig.articles[0].version, Some(2));
    assert!(fig.articles[0].is_embargoed);
    assert_eq!(fig.articles[0].categories, vec!["Information Systems"]);
    assert_eq!(fig.authors.len(), 1);
    assert_eq!(fig.authors[0].full_name.as_deref(), Some("Ada Lovelace"));
    assert_eq!(fig.files.len(), 1);
    assert_eq!(fig.files[0].size_bytes, Some(4096));

    let dv = parse_dataverse_str(&fixture("dataverse_sample.json"), None).unwrap();
    assert_eq!(dv.datasets.len(), 1);
    assert_eq!(dv.datasets[0].dataset_id, "4200");
    assert_eq!(dv.datasets[0].identifier.as_deref(), Some("FK2/ABCDEF"));
    assert_eq!(dv.datasets[0].version_number, Some(1));
    assert_eq!(dv.datasets[0].version_minor_number, Some(2));
    assert_eq!(
        dv.datasets[0].title.as_deref(),
        Some("Synthetic Dataverse Study")
    );
    assert_eq!(dv.authors.len(), 1);
    assert_eq!(dv.authors[0].identifier_scheme.as_deref(), Some("ISNI"));
    assert_eq!(dv.fields.len(), 6);
    assert!(dv.fields.iter().any(|f| f.block_name == "geospatial"));
    assert_eq!(dv.files.len(), 1);
    assert_eq!(dv.files[0].checksum_type.as_deref(), Some("MD5"));

    let dr = parse_dryad_str(&fixture("dryad_sample.json"), None).unwrap();
    assert_eq!(dr.datasets.len(), 1);
    assert_eq!(dr.datasets[0].dataset_id, "9001");
    assert_eq!(
        dr.datasets[0].manuscript_number.as_deref(),
        Some("MS-2026-42")
    );
    assert_eq!(dr.datasets[0].storage_size, Some(8192));
    assert_eq!(dr.authors.len(), 1);
    assert_eq!(
        dr.authors[0].affiliation_ror.as_deref(),
        Some("https://ror.org/00example")
    );
    assert_eq!(dr.related.len(), 1);
    assert_eq!(dr.funding.len(), 1);
    assert_eq!(dr.funding[0].award_number.as_deref(), Some("EF-99"));

    let osf = parse_osf_str(&fixture("osf_sample.json"), None).unwrap();
    assert_eq!(osf.nodes.len(), 1);
    assert_eq!(osf.nodes[0].node_id, "abc12");
    assert!(osf.nodes[0].is_public);
    assert_eq!(osf.nodes[0].parent_id.as_deref(), Some("root0"));
    assert_eq!(osf.contributors.len(), 1);
    assert_eq!(
        osf.contributors[0].full_name.as_deref(),
        Some("Emmy Noether")
    );
    assert_eq!(osf.files.len(), 1);
    assert_eq!(osf.files[0].provider.as_deref(), Some("osfstorage"));
    assert_eq!(
        osf.files[0].md5.as_deref(),
        Some("11111111111111111111111111111111")
    );
}

#[test]
fn manifests_and_drift_audit() {
    let cff = parse_citation_cff(&fixture("citation_cff_sample.cff")).unwrap();
    assert_eq!(cff.len(), 1);
    assert_eq!(cff[0].cff_version.as_deref(), Some("1.2.0"));
    assert_eq!(cff[0].doi.as_deref(), Some("10.5281/zenodo.25806929"));
    assert_eq!(cff[0].author_names, vec!["Mark G. Bilby"]);
    assert_eq!(
        cff[0].author_orcids,
        vec!["https://orcid.org/0000-0003-0100-6634"]
    );

    let cff_m = parse_citation_cff(&fixture("citation_cff_multi.cff")).unwrap();
    assert_eq!(cff_m.len(), 1);
    assert_eq!(cff_m[0].license.as_deref(), Some("MIT, Apache-2.0"));
    assert_eq!(cff_m[0].doi.as_deref(), Some("10.5555/multi.123"));
    assert_eq!(cff_m[0].author_names.len(), 2);
    assert!(cff_m[0].author_orcids[0].is_empty());

    // Indent-0 sequence + block scalar
    let cff_z = parse_citation_cff(
        "cff-version: 1.2.0\ntitle: Zero Indent\nabstract: |\n  Line one\n  Line two\nauthors:\n\
         - given-names: Ada\n  family-names: Lovelace\nlicense: MIT\n",
    )
    .unwrap();
    assert_eq!(cff_z.len(), 1);
    assert_eq!(cff_z[0].author_names, vec!["Ada Lovelace"]);
    assert_eq!(cff_z[0].license.as_deref(), Some("MIT"));

    let z = parse_zenodo_json(&fixture("zenodo_json_sample.json")).unwrap();
    assert_eq!(z.len(), 1);
    assert_eq!(z[0].title.as_deref(), Some("REFINErs"));
    assert_eq!(z[0].keywords.len(), 4);

    let cm = parse_codemeta_json(&fixture("codemeta_sample.json")).unwrap();
    assert_eq!(cm.len(), 1);
    assert_eq!(cm[0].name.as_deref(), Some("REFINErs"));
    assert_eq!(
        cm[0].author_orcids[0],
        "https://orcid.org/0000-0003-0100-6634"
    );

    // CodeMeta softwareVersion + single-object identifier + license.url
    let cm_ext = parse_codemeta_json(
        r#"{"name":"CM","softwareVersion":"3.1.0","license":{"url":"https://spdx.org/licenses/MIT"},"identifier":{"value":"10.5555/cm"}}"#,
    )
    .unwrap();
    assert_eq!(cm_ext.len(), 1);
    assert_eq!(cm_ext[0].version.as_deref(), Some("3.1.0"));
    assert_eq!(cm_ext[0].identifier.as_deref(), Some("10.5555/cm"));
    assert_eq!(
        cm_ext[0].license.as_deref(),
        Some("https://spdx.org/licenses/MIT")
    );

    let bundle = parse_inveniordm_str(&fixture("inveniordm_sample.json"), None).unwrap();
    let drift0 = audit_inveniordm_deposit(
        &bundle.records[0],
        &bundle.creators,
        &bundle.rights,
        cff.first(),
    );
    assert!(drift0.missing_primary_orcid);
    assert!(drift0.missing_copyright);
    assert!(!drift0.license_mismatch);

    let drift1 =
        audit_inveniordm_deposit(&bundle.records[1], &bundle.creators, &bundle.rights, None);
    assert!(!drift1.missing_primary_orcid);
    assert!(!drift1.missing_copyright);

    let parity = compare_manifest_licenses(cff.first(), z.first(), cm.first());
    assert!(parity.all_consistent);
    assert_eq!(parity.cff_spdx.as_deref(), Some("BSD-3-Clause"));
}

#[test]
fn online_workflows_match_cpp() {
    assert_eq!(resolve_endpoint("", false), "https://zenodo.org");
    assert_eq!(resolve_endpoint("", true), "https://sandbox.zenodo.org");
    assert!(validate_endpoint_security("http://127.0.0.1:8080").is_ok());
    assert!(validate_endpoint_security("http://zenodo.org").is_err());
    assert_eq!(url_encode("a b&c=1"), "a%20b%26c%3D1");
    assert_eq!(path_basename("C:\\dir\\pkg.zip"), "pkg.zip");
    assert_eq!(redact_secret("tok=SECRET!", "SECRET"), "tok=[REDACTED]!");
    assert_eq!(build_file_init_json("a.zip"), r#"[{"key":"a.zip"}]"#);

    // Merge metadata preserves pids + RFC 7396 null deletion
    let merged = merge_inveniordm_metadata(
        r#"{"pids":{"doi":{"identifier":"10.5555/x"}},"metadata":{"title":"Old","notes":"RemoveMe"}}"#,
        r#"{"notes":null,"version":"2.0"}"#,
    )
    .unwrap();
    assert!(merged.draft_json.contains("\"pids\""));
    assert!(!merged.draft_json.contains("\"notes\""));
    assert!(merged.draft_json.contains("\"version\":\"2.0\""));
    assert_eq!(merged.changed_keys.len(), 2);

    // OAI-PMH 2-page harvest
    let mut oai_calls = 0usize;
    let mut oai_mock = |req: &HttpRequest| {
        oai_calls += 1;
        if oai_calls == 1 {
            assert!(req.url.contains("metadataPrefix=oai_dc"));
            HttpReply {
                status: 200,
                body: "<OAI-PMH><ListRecords><record><header><identifier>oai:t:1</identifier><datestamp>2026-01-01</datestamp></header>\
                       <metadata><oai_dc:dc><dc:title>One</dc:title></oai_dc:dc></metadata></record>\
                       <resumptionToken>p2</resumptionToken></ListRecords></OAI-PMH>"
                    .to_owned(),
                error: None,
            }
        } else {
            assert!(req.url.contains("resumptionToken=p2"));
            HttpReply {
                status: 200,
                body: "<OAI-PMH><ListRecords><record><header><identifier>oai:t:2</identifier><datestamp>2026-01-02</datestamp></header>\
                       <metadata><oai_dc:dc><dc:title>Two</dc:title></oai_dc:dc></metadata></record></ListRecords></OAI-PMH>"
                    .to_owned(),
                error: None,
            }
        }
    };
    let harvested = harvest_oai_pages(
        &mut oai_mock,
        "https://example.org/oai",
        &OaiHarvestOptions {
            metadata_prefix: "oai_dc",
            max_pages: Some(5),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(harvested.len(), 2);
    assert_eq!(oai_calls, 2);

    // Loop detection + noRecordsMatch + badArgument
    let mut loop_mock = |_: &HttpRequest| HttpReply {
        status: 200,
        body:
            "<OAI-PMH><ListRecords><resumptionToken>same</resumptionToken></ListRecords></OAI-PMH>"
                .to_owned(),
        error: None,
    };
    assert!(
        harvest_oai_pages(
            &mut loop_mock,
            "https://example.org/oai",
            &OaiHarvestOptions::default()
        )
        .is_err()
    );

    let mut nrm_mock = |_: &HttpRequest| HttpReply {
        status: 200,
        body: r#"<OAI-PMH><error code="noRecordsMatch">none</error></OAI-PMH>"#.to_owned(),
        error: None,
    };
    assert!(
        harvest_oai_pages(
            &mut nrm_mock,
            "https://example.org/oai",
            &OaiHarvestOptions::default()
        )
        .unwrap()
        .is_empty()
    );

    let mut bad_mock = |_: &HttpRequest| HttpReply {
        status: 200,
        body: r#"<OAI-PMH><error code="badArgument">bad</error></OAI-PMH>"#.to_owned(),
        error: None,
    };
    assert!(
        harvest_oai_pages(
            &mut bad_mock,
            "https://example.org/oai",
            &OaiHarvestOptions::default()
        )
        .is_err()
    );

    // OAI Identify / ListSets / ListMetadataFormats over transport
    let mut verb_mock = |req: &HttpRequest| {
        if req.url.contains("verb=Identify") {
            HttpReply {
                status: 200,
                body: "<OAI-PMH><Identify><repositoryName>R</repositoryName><protocolVersion>2.0</protocolVersion></Identify></OAI-PMH>"
                    .to_owned(),
                error: None,
            }
        } else if req.url.contains("verb=ListSets") {
            HttpReply {
                status: 200,
                body: "<OAI-PMH><ListSets><set><setSpec>s1</setSpec><setName>Set 1</setName></set></ListSets></OAI-PMH>"
                    .to_owned(),
                error: None,
            }
        } else {
            HttpReply {
                status: 200,
                body: "<OAI-PMH><ListMetadataFormats><metadataFormat><metadataPrefix>oai_dc</metadataPrefix></metadataFormat></ListMetadataFormats></OAI-PMH>"
                    .to_owned(),
                error: None,
            }
        }
    };
    assert_eq!(
        fetch_oai_identify(&mut verb_mock, "https://example.org/oai")
            .unwrap()
            .repository_name
            .as_deref(),
        Some("R")
    );
    assert_eq!(
        fetch_oai_sets(&mut verb_mock, "https://example.org/oai", Some(2))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        fetch_oai_metadata_formats(&mut verb_mock, "https://example.org/oai", None)
            .unwrap()
            .len(),
        1
    );

    // InvenioRDM fetch / search / user_records
    let existing =
        r#"{"id":"42","metadata":{"title":"Old","version":"1.0"},"access":{"record":"public"}}"#;
    let patch = r#"{"copyright":"Copyright (c) 2026","version":"1.1"}"#;
    let mut search_mock = |req: &HttpRequest| {
        if req.url.contains("/api/records/42") {
            HttpReply {
                status: 200,
                body: existing.to_owned(),
                error: None,
            }
        } else {
            HttpReply {
                status: 200,
                body: format!(r#"{{"hits":{{"hits":[{existing}]}}}}"#),
                error: None,
            }
        }
    };
    assert_eq!(
        fetch_inveniordm_record(&mut search_mock, "https://zenodo.org", "42", None).unwrap(),
        existing
    );
    assert_eq!(
        search_inveniordm_records(
            &mut search_mock,
            "https://zenodo.org",
            "arcopolis",
            &InvenioSearchOptions {
                sort: Some("newest"),
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        1
    );
    assert!(
        search_inveniordm_user_records(
            &mut search_mock,
            "https://zenodo.org",
            "",
            &InvenioSearchOptions::default()
        )
        .is_err()
    );
    assert_eq!(
        search_inveniordm_user_records(
            &mut search_mock,
            "https://zenodo.org",
            "",
            &InvenioSearchOptions {
                bearer_token: Some("TOK"),
                ..Default::default()
            }
        )
        .unwrap()
        .len(),
        1
    );

    // Dry-run metadata update is GET-only
    let methods = std::cell::RefCell::new(Vec::new());
    let mut dry_mock = |req: &HttpRequest| {
        methods.borrow_mut().push(req.method);
        HttpReply {
            status: 200,
            body: existing.to_owned(),
            error: None,
        }
    };
    let dr = update_inveniordm_metadata(
        &mut dry_mock,
        "https://zenodo.org",
        "42",
        patch,
        "",
        false,
        false,
    );
    assert!(dr.dry_run && !dr.applied && *methods.borrow() == vec![HttpMethod::Get]);

    // Missing token refused on apply
    let no_tok = update_inveniordm_metadata(
        &mut dry_mock,
        "https://zenodo.org",
        "42",
        patch,
        "",
        true,
        false,
    );
    assert!(!no_tok.applied && no_tok.message.contains("token"));

    // Failed PUT discards newly unlocked draft and redacts secret
    let mut deleted_draft = false;
    let mut fail_put = |req: &HttpRequest| match req.method {
        HttpMethod::Get if req.url.contains("/draft") => HttpReply {
            status: 404,
            body: "no draft".to_owned(),
            error: None,
        },
        HttpMethod::Get => HttpReply {
            status: 200,
            body: existing.to_owned(),
            error: None,
        },
        HttpMethod::Post if req.url.contains("/draft") => HttpReply {
            status: 201,
            body: existing.to_owned(),
            error: None,
        },
        HttpMethod::Put => HttpReply {
            status: 400,
            body: "bad metadata SECRET_TOK".to_owned(),
            error: None,
        },
        HttpMethod::Delete => {
            deleted_draft = true;
            HttpReply {
                status: 204,
                body: String::new(),
                error: None,
            }
        }
        _ => HttpReply {
            status: 500,
            ..Default::default()
        },
    };
    let failed = update_inveniordm_metadata(
        &mut fail_put,
        "https://zenodo.org",
        "42",
        patch,
        "SECRET_TOK",
        true,
        true,
    );
    assert!(!failed.applied && !failed.published && failed.draft_discarded && deleted_draft);
    assert!(!failed.message.contains("SECRET_TOK") && failed.message.contains("[REDACTED]"));

    // 403 on GET /draft does NOT fall through to POST /draft
    let posted_on_403 = std::cell::Cell::new(false);
    let mut auth_fail = |req: &HttpRequest| {
        if req.method == HttpMethod::Get && req.url.contains("/draft") {
            return HttpReply {
                status: 403,
                body: r#"{"message":"forbidden"}"#.to_owned(),
                error: None,
            };
        }
        if req.method == HttpMethod::Post {
            posted_on_403.set(true);
        }
        HttpReply {
            status: 200,
            body: r#"{"id":"42","metadata":{"title":"T"}}"#.to_owned(),
            error: None,
        }
    };
    let r403_dry = update_inveniordm_metadata(
        &mut auth_fail,
        "https://zenodo.org",
        "42",
        r#"{"title":"New"}"#,
        "TOK",
        false,
        false,
    );
    assert!(r403_dry.dry_run && r403_dry.status_code == 403 && !posted_on_403.get());

    let r403 = update_inveniordm_metadata(
        &mut auth_fail,
        "https://zenodo.org",
        "42",
        r#"{"title":"New"}"#,
        "TOK",
        true,
        false,
    );
    assert!(!r403.applied && r403.status_code == 403 && !posted_on_403.get());

    // 3-step file upload (init -> PUT content -> commit) without publish
    let mut steps = Vec::new();
    let mut up_mock = |req: &HttpRequest| {
        if req.method == HttpMethod::Get && req.url.contains("/draft") {
            return HttpReply {
                status: 200,
                body: existing.to_owned(),
                error: None,
            };
        }
        if req.method == HttpMethod::Post
            && req.url.contains("/draft/files")
            && !req.url.contains("/commit")
        {
            steps.push("init");
            return HttpReply {
                status: 201,
                body: "{}".to_owned(),
                error: None,
            };
        }
        if req.method == HttpMethod::Put && req.url.contains("/content") {
            assert_eq!(
                req.content_type.as_deref(),
                Some("application/octet-stream")
            );
            assert_eq!(req.body, b"hello");
            steps.push("put");
            return HttpReply {
                status: 200,
                body: "{}".to_owned(),
                error: None,
            };
        }
        if req.method == HttpMethod::Post && req.url.contains("/commit") {
            steps.push("commit");
            return HttpReply {
                status: 200,
                body: "{}".to_owned(),
                error: None,
            };
        }
        HttpReply {
            status: 500,
            ..Default::default()
        }
    };
    let up = upload_inveniordm_file(
        &mut up_mock,
        "https://sandbox.zenodo.org",
        "42",
        "/tmp/data.txt",
        b"hello",
        "TOK",
        true,
        false,
    );
    assert!(up.applied && !up.published && steps == vec!["init", "put", "commit"]);

    // create_draft, publish_draft, delete_draft, delete_file, new_version
    let del_calls = std::cell::Cell::new(0usize);
    let mut mgmt_mock = |req: &HttpRequest| match req.method {
        HttpMethod::Delete => {
            del_calls.set(del_calls.get() + 1);
            HttpReply {
                status: 204,
                body: String::new(),
                error: None,
            }
        }
        HttpMethod::Post if req.url.ends_with("/api/records") => HttpReply {
            status: 201,
            body: r#"{"id":"99"}"#.to_owned(),
            error: None,
        },
        HttpMethod::Post if req.url.contains("/publish") => HttpReply {
            status: 202,
            body: r#"{"id":"99"}"#.to_owned(),
            error: None,
        },
        HttpMethod::Post if req.url.contains("/versions") => HttpReply {
            status: 201,
            body: r#"{"id":"43"}"#.to_owned(),
            error: None,
        },
        _ => HttpReply {
            status: 404,
            ..Default::default()
        },
    };
    let created = create_inveniordm_draft(
        &mut mgmt_mock,
        "https://zenodo.org",
        r#"{"title":"New"}"#,
        "TOK",
        true,
        false,
    );
    assert!(created.applied && !created.published && created.record_id == "99");
    let pubbed = publish_inveniordm_draft(&mut mgmt_mock, "https://zenodo.org", "99", "TOK", true);
    assert!(pubbed.applied && pubbed.published);
    assert!(
        delete_inveniordm_draft(&mut mgmt_mock, "https://zenodo.org", "42", "TOK", false).dry_run
            && del_calls.get() == 0
    );
    assert!(
        delete_inveniordm_draft(&mut mgmt_mock, "https://zenodo.org", "42", "TOK", true).applied
            && del_calls.get() == 1
    );
    assert!(
        delete_inveniordm_file(
            &mut mgmt_mock,
            "https://zenodo.org",
            "42",
            "a.txt",
            "TOK",
            true
        )
        .applied
            && del_calls.get() == 2
    );
    let nv = new_inveniordm_version(&mut mgmt_mock, "https://zenodo.org", "42", "TOK", true);
    assert!(nv.applied && nv.record_id == "43");
}
