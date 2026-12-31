//! Scholarly repository and deposit metadata crosswalk for Rust.
//!
//! `arcopolis` is the pure-Rust counterpart to the `duckdb-arcopolis` DuckDB
//! Community Extension, covering the full 76-function scholarly repository data
//! model and transport-agnostic OAI-PMH / InvenioRDM workflows without pulling
//! in an HTTP client, async runtime, or C library.
//!
//! It deliberately reuses mature crates rather than reimplementing generic
//! codecs:
//!
//! - [`quick_xml`] for streaming XML tokenization, entity decoding, and CDATA.
//! - [`serde_json`] for strict RFC 8259 JSON/JSONL streaming and RFC 7396 merge
//!   patching.
//! - [`yaml_rust2`] for YAML 1.2 parsing of `CITATION.cff` manifests.
//! - [`spdx`] for canonical SPDX license ID and expression validation.
//!
//! It also deliberately avoids duplicating domain crates you can compose
//! alongside it:
//!
//! - Use [`yorc`](https://crates.io/crates/yorc) (`mgbilby/yorc-rs`) for ORCID
//!   v3.0 records and ISO 7064 MOD 11-2 validation/normalization.
//! - Use [`isni`](https://crates.io/crates/isni) for ISNI validation.
//! - Use [`marcrs`](https://crates.io/crates/marcrs) for MARC 21 / MARCXML.
//! - Use [`oai-pmh`](https://crates.io/crates/oai-pmh) or your preferred HTTP
//!   client as an [`online::HttpTransport`] adapter for live OAI-PMH harvesting.
//! - Use [`commonmeta`](https://crates.io/crates/commonmeta) if you need broad
//!   scholarly format conversion, BibTeX/RIS/CSL rendering, or live API pushes.

#![forbid(unsafe_code)]

pub mod error;

#[cfg(feature = "audit")]
pub mod audit;
#[cfg(feature = "drift")]
pub mod drift;
#[cfg(feature = "inveniordm")]
pub mod inveniordm;
#[cfg(feature = "manifests")]
pub mod manifests;
#[cfg(feature = "oai")]
pub mod oai;
#[cfg(feature = "online")]
pub mod online;
#[cfg(feature = "platforms")]
pub mod platforms;

pub use error::{Error, Result};
