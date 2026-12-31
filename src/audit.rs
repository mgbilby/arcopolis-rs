//! Non-duplicative SPDX license normalization and validation helpers.
//!
//! SPDX validation and expression parsing delegate directly to the
//! [`spdx`](https://crates.io/crates/spdx) crate. This module supplies the gap
//! on top: mapping human-readable license names, slugs, and SPDX / Creative
//! Commons URLs to canonical SPDX identifiers with exact parity against
//! `duckdb-arcopolis`'s `normalize_spdx`.

fn starts_with_ignore_ascii_case(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn fold_license_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_dash = false;
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

const SPDX_ALIASES: &[(&str, &str)] = &[
    ("mit", "MIT"),
    ("mit-license", "MIT"),
    ("the-mit-license", "MIT"),
    ("mit-0", "MIT-0"),
    ("mit-no-attribution", "MIT-0"),
    ("bsd-3-clause", "BSD-3-Clause"),
    ("bsd-3-clause-license", "BSD-3-Clause"),
    ("bsd-3-clause-new-or-revised-license", "BSD-3-Clause"),
    ("bsd-3", "BSD-3-Clause"),
    ("bsd3", "BSD-3-Clause"),
    ("bsd-2-clause", "BSD-2-Clause"),
    ("bsd-2-clause-license", "BSD-2-Clause"),
    ("bsd-2-clause-simplified-license", "BSD-2-Clause"),
    ("bsd-2", "BSD-2-Clause"),
    ("0bsd", "0BSD"),
    ("bsd-0-clause", "0BSD"),
    ("bsd-zero-clause-license", "0BSD"),
    ("apache-2.0", "Apache-2.0"),
    ("apache-2", "Apache-2.0"),
    ("apache-license-2.0", "Apache-2.0"),
    ("apache-license-version-2.0", "Apache-2.0"),
    ("asl-2.0", "Apache-2.0"),
    ("isc", "ISC"),
    ("isc-license", "ISC"),
    ("unlicense", "Unlicense"),
    ("the-unlicense", "Unlicense"),
    ("zlib", "Zlib"),
    ("zlib-license", "Zlib"),
    ("bsl-1.0", "BSL-1.0"),
    ("boost-software-license-1.0", "BSL-1.0"),
    ("epl-1.0", "EPL-1.0"),
    ("epl-2.0", "EPL-2.0"),
    ("eclipse-public-license-2.0", "EPL-2.0"),
    ("cpl-1.0", "CPL-1.0"),
    ("cddl-1.0", "CDDL-1.0"),
    ("mpl-1.1", "MPL-1.1"),
    ("mpl-2.0", "MPL-2.0"),
    ("mozilla-public-license-2.0", "MPL-2.0"),
    ("gpl-1.0", "GPL-1.0-only"),
    ("gpl-1.0-only", "GPL-1.0-only"),
    ("gpl-1.0-or-later", "GPL-1.0-or-later"),
    ("gpl-2.0", "GPL-2.0-only"),
    ("gpl-2.0-only", "GPL-2.0-only"),
    ("gpl-2.0-or-later", "GPL-2.0-or-later"),
    ("gpl-3.0", "GPL-3.0-only"),
    ("gpl-3.0-only", "GPL-3.0-only"),
    ("gpl-3.0-or-later", "GPL-3.0-or-later"),
    ("gplv3", "GPL-3.0-only"),
    ("gnu-general-public-license-v3.0", "GPL-3.0-only"),
    ("gnu-general-public-license-v3.0-only", "GPL-3.0-only"),
    (
        "gnu-general-public-license-v3.0-or-later",
        "GPL-3.0-or-later",
    ),
    ("lgpl-2.0", "LGPL-2.0-only"),
    ("lgpl-2.0-only", "LGPL-2.0-only"),
    ("lgpl-2.0-or-later", "LGPL-2.0-or-later"),
    ("lgpl-2.1", "LGPL-2.1-only"),
    ("lgpl-2.1-only", "LGPL-2.1-only"),
    ("lgpl-2.1-or-later", "LGPL-2.1-or-later"),
    ("lgpl-3.0", "LGPL-3.0-only"),
    ("lgpl-3.0-only", "LGPL-3.0-only"),
    ("lgpl-3.0-or-later", "LGPL-3.0-or-later"),
    ("agpl-3.0", "AGPL-3.0-only"),
    ("agpl-3.0-only", "AGPL-3.0-only"),
    ("agpl-3.0-or-later", "AGPL-3.0-or-later"),
    ("cc0-1.0", "CC0-1.0"),
    ("cc0", "CC0-1.0"),
    ("cc-zero", "CC0-1.0"),
    ("creative-commons-zero-v1.0-universal", "CC0-1.0"),
    ("publicdomain-zero-1.0", "CC0-1.0"),
    ("zero-1.0", "CC0-1.0"),
    ("cc-by-2.0", "CC-BY-2.0"),
    ("by-2.0", "CC-BY-2.0"),
    ("cc-by-2.5", "CC-BY-2.5"),
    ("by-2.5", "CC-BY-2.5"),
    ("cc-by-3.0", "CC-BY-3.0"),
    ("by-3.0", "CC-BY-3.0"),
    ("cc-by-3.0-at", "CC-BY-3.0-AT"),
    ("cc-by-4.0", "CC-BY-4.0"),
    ("cc-by-4.0-international", "CC-BY-4.0"),
    ("by-4.0", "CC-BY-4.0"),
    (
        "creative-commons-attribution-4.0-international",
        "CC-BY-4.0",
    ),
    ("cc-by-sa-2.0", "CC-BY-SA-2.0"),
    ("by-sa-2.0", "CC-BY-SA-2.0"),
    ("cc-by-sa-3.0", "CC-BY-SA-3.0"),
    ("by-sa-3.0", "CC-BY-SA-3.0"),
    ("cc-by-sa-4.0", "CC-BY-SA-4.0"),
    ("by-sa-4.0", "CC-BY-SA-4.0"),
    (
        "creative-commons-attribution-sharealike-4.0-international",
        "CC-BY-SA-4.0",
    ),
    ("cc-by-nc-2.0", "CC-BY-NC-2.0"),
    ("by-nc-2.0", "CC-BY-NC-2.0"),
    ("cc-by-nc-3.0", "CC-BY-NC-3.0"),
    ("by-nc-3.0", "CC-BY-NC-3.0"),
    ("cc-by-nc-4.0", "CC-BY-NC-4.0"),
    ("by-nc-4.0", "CC-BY-NC-4.0"),
    ("cc-by-nc-sa-3.0", "CC-BY-NC-SA-3.0"),
    ("by-nc-sa-3.0", "CC-BY-NC-SA-3.0"),
    ("cc-by-nc-sa-4.0", "CC-BY-NC-SA-4.0"),
    ("by-nc-sa-4.0", "CC-BY-NC-SA-4.0"),
    ("cc-by-nd-3.0", "CC-BY-ND-3.0"),
    ("by-nd-3.0", "CC-BY-ND-3.0"),
    ("cc-by-nd-4.0", "CC-BY-ND-4.0"),
    ("by-nd-4.0", "CC-BY-ND-4.0"),
    ("cc-by-nc-nd-2.0", "CC-BY-NC-ND-2.0"),
    ("by-nc-nd-2.0", "CC-BY-NC-ND-2.0"),
    ("cc-by-nc-nd-3.0", "CC-BY-NC-ND-3.0"),
    ("by-nc-nd-3.0", "CC-BY-NC-ND-3.0"),
    ("cc-by-nc-nd-4.0", "CC-BY-NC-ND-4.0"),
    ("by-nc-nd-4.0", "CC-BY-NC-ND-4.0"),
    ("cc-pddc", "CC-PDDC"),
    ("lppl-1.3c", "LPPL-1.3c"),
    ("ofl-1.1", "OFL-1.1"),
    ("sil-open-font-license-1.1", "OFL-1.1"),
    ("gfdl-1.3", "GFDL-1.3-only"),
    ("gfdl-1.3-only", "GFDL-1.3-only"),
    ("postgresql", "PostgreSQL"),
    ("python-2.0", "Python-2.0"),
    ("artistic-1.0", "Artistic-1.0"),
    ("artistic-2.0", "Artistic-2.0"),
    ("odbl-1.0", "ODbL-1.0"),
    ("odc-by-1.0", "ODC-By-1.0"),
    ("pddl-1.0", "PDDL-1.0"),
    ("blueoak-1.0.0", "BlueOak-1.0.0"),
    ("eupl-1.2", "EUPL-1.2"),
    ("wtfpl", "WTFPL"),
];

/// Map common license variants (`"mit-license"`, `"MIT License"`, SPDX URLs,
/// Creative Commons URLs/names) to canonical SPDX identifiers.
///
/// Canonical lookups are backed by [`spdx::license_id`] so every official SPDX
/// identifier (including case-insensitive matches) resolves to its exact
/// canonical spelling. Returns `None` for empty/whitespace-only input.
pub fn normalize_spdx(raw: &str) -> Option<String> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    const PREFIXES: &[&str] = &[
        "https://spdx.org/licenses/",
        "http://spdx.org/licenses/",
        "https://opensource.org/licenses/",
        "http://opensource.org/licenses/",
        "https://opensource.org/license/",
        "http://opensource.org/license/",
        "https://creativecommons.org/licenses/",
        "http://creativecommons.org/licenses/",
        "https://creativecommons.org/publicdomain/",
        "http://creativecommons.org/publicdomain/",
    ];
    for prefix in PREFIXES {
        if starts_with_ignore_ascii_case(s, prefix) {
            s = &s[prefix.len()..];
            break;
        }
    }
    s = s.trim_end_matches('/');
    if s.len() > 5
        && (s[s.len() - 5..].eq_ignore_ascii_case(".html")
            || s[s.len() - 5..].eq_ignore_ascii_case(".json"))
    {
        s = &s[..s.len() - 5];
    }
    s = s.trim();
    if s.is_empty() {
        return None;
    }

    // 1. Common prose / slug / Creative Commons / canonicalized alias table
    //    (checked first so deprecated shorthands like GPL-2.0 normalize to
    //    GPL-2.0-only, matching `duckdb-arcopolis`).
    let key = fold_license_key(s);
    for &(alias, canonical) in SPDX_ALIASES {
        if key == alias {
            return Some(canonical.to_owned());
        }
    }

    // 2. Official SPDX registry exact match (via `spdx` crate).
    if let Some(lic) = spdx::license_id(s) {
        return Some(lic.name.to_owned());
    }

    // 3. Fallback: case-insensitive match against the official SPDX list (id or full name).
    if let Some(lic) = spdx::identifiers::LICENSES.iter().find(|lic| {
        lic.name.eq_ignore_ascii_case(s)
            || lic.full_name.eq_ignore_ascii_case(s)
            || fold_license_key(lic.name) == key
            || fold_license_key(lic.full_name) == key
    }) {
        return Some(lic.name.to_owned());
    }

    Some(s.to_owned())
}

/// Returns `true` if `id` is a valid SPDX license identifier according to the
/// [`spdx`] crate (without alias guessing).
pub fn is_valid_spdx_id(id: &str) -> bool {
    spdx::license_id(id.trim()).is_some()
}

/// Validate an SPDX license expression using [`spdx::Expression::parse`].
pub fn validate_spdx_expression(expr: &str) -> bool {
    spdx::Expression::parse(expr.trim()).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spdx_uses_registry_and_matches_cpp_table() {
        assert!(is_valid_spdx_id("MIT"));
        assert!(is_valid_spdx_id("BSD-3-Clause"));
        assert!(!is_valid_spdx_id("MIT License"));
        assert!(validate_spdx_expression("MIT OR Apache-2.0"));
        assert_eq!(normalize_spdx("Zlib License").as_deref(), Some("Zlib"));
        assert_eq!(normalize_spdx("cc-by-4.0").as_deref(), Some("CC-BY-4.0"));
        assert_eq!(normalize_spdx("MIT-0").as_deref(), Some("MIT-0"));
        assert_eq!(
            normalize_spdx("https://creativecommons.org/licenses/by-nc/3.0/").as_deref(),
            Some("CC-BY-NC-3.0")
        );
        assert_eq!(normalize_spdx("odc-by-1.0").as_deref(), Some("ODC-By-1.0"));
        assert_eq!(normalize_spdx("GPL-1.0").as_deref(), Some("GPL-1.0-only"));
        assert_eq!(normalize_spdx("LGPL-2.0").as_deref(), Some("LGPL-2.0-only"));
        assert_eq!(normalize_spdx("OFL-1.1").as_deref(), Some("OFL-1.1"));
        assert_eq!(normalize_spdx("   "), None);
    }
}
