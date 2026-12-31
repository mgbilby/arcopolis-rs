# Security policy

## Reporting a vulnerability

Please report security problems privately through GitHub's
[private vulnerability reporting](https://github.com/mgbilby/arcopolis-rs/security/advisories/new)
for this repository, not in a public issue. Include what you ran and, if you
can share it, the input that triggers the problem.

Only the latest release is supported with fixes.

## What `arcopolis-rs` protects against

**Documents are untrusted input.** Parsing any OAI-PMH XML document,
InvenioRDM / Figshare / Dataverse / Dryad / OSF JSON/JSONL stream,
`CITATION.cff`, `.zenodo.json`, or `codemeta.json` file — however malformed or
hostile — should return a value or an `Err`, never panic:

- `#![forbid(unsafe_code)]` across the entire crate.
- **No bundled network stack or filesystem side effects.** Offline parsers
  accept only `&str` or caller-provided `BufRead` streams; `online` workflows
  are transport-agnostic (`HttpTransport`).
- **Transport & credential safeguards (`online`):**
  - Non-loopback plaintext `http://` endpoints are refused (only `https://`, or
    `http://` on `localhost`, `127.0.0.1`, or `[::1]`).
  - Bearer tokens are read strictly from environment variables via
    `read_token_env` / `token_env_present` and redacted (`[REDACTED]`) from
    returned errors.
  - All mutating InvenioRDM workflows default to dry-run (`apply = false`),
    gate publishing explicitly (`publish = false`), and automatically discard
    newly unlocked edit drafts if a write fails.
- **No DTD or custom entity expansion.** `quick-xml` ignores `DOCTYPE`
  declarations, and only predefined XML entities plus numeric character
  references are decoded in a single pass.
- **Bounded memory & depth:** XML nesting depth is capped at `128`, single
  OAI-PMH `<record>` payloads at `MAX_RECORD_BYTES` (`64 MiB`), and single
  JSON objects at `MAX_OBJECT_BYTES` (`64 MiB`).

A panic, a hang, secret leakage, non-HTTPS bypass, or unbounded memory use on a
capped path is a vulnerability; please report it.
