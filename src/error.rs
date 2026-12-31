use std::fmt;

/// Convenience result alias for `arcopolis` operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned by parsing, auditing, and transport-agnostic workflow operations.
#[derive(Debug)]
pub enum Error {
    /// Underlying I/O error while reading a stream or file.
    Io(std::io::Error),
    /// Malformed or oversized XML payload.
    Xml(String),
    /// Malformed JSON or JSONL record.
    Json(String),
    /// Malformed YAML manifest (e.g. `CITATION.cff`).
    Yaml(String),
    /// Input exceeded a configured safety bound (e.g. record size or nesting).
    LimitExceeded(String),
    /// Endpoint or credential security policy violation.
    Security(String),
    /// Repository API or OAI-PMH protocol error.
    Protocol(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Xml(msg) => write!(f, "XML error: {msg}"),
            Self::Json(msg) => write!(f, "JSON error: {msg}"),
            Self::Yaml(msg) => write!(f, "YAML error: {msg}"),
            Self::LimitExceeded(msg) => write!(f, "limit exceeded: {msg}"),
            Self::Security(msg) => write!(f, "security error: {msg}"),
            Self::Protocol(msg) => write!(f, "protocol error: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
