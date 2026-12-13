//! Typed storage failures. A load never mutates state; the caller keeps its old value
//! until a whole valid document has been parsed and validated.

use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::model::settings::SettingsError;
use crate::model::validation::ValidationError;

/// Why a document file could not become an in-memory value.
#[derive(Debug, Error)]
pub enum LoadError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot decompress {path}: {source}")]
    Decompress {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot parse {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{path} is not a {expected} document (found {found:?})")]
    Format {
        path: PathBuf,
        found: String,
        expected: &'static str,
    },
    #[error("{path} has unsupported document version {found}")]
    Version { path: PathBuf, found: u32 },
    #[error("{path} is invalid: {source}")]
    Validation {
        path: PathBuf,
        #[source]
        source: ValidationError,
    },
}

/// Why a document or settings file could not be written.
#[derive(Debug, Error)]
pub enum SaveError {
    #[error("refusing to save {path}: {source}")]
    Invalid {
        path: PathBuf,
        #[source]
        source: ValidationError,
    },
    #[error("refusing to save {path}: {source}")]
    Settings {
        path: PathBuf,
        #[source]
        source: SettingsError,
    },
    #[error("cannot serialize {path}: {source}")]
    Serialize {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("writing {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
