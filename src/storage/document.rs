//! Shared JSON load/save plumbing: parse bytes, classify header failures, serialize
//! canonically and hand the bytes to the atomic writer.

use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::validation::ValidationError;

use super::atomic;
use super::errors::{LoadError, SaveError};

/// Read and parse a document. Structural validation belongs to the caller.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<T, LoadError> {
    let bytes = fs::read(path).map_err(|source| LoadError::Io {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|source| LoadError::Parse {
        path: path.to_owned(),
        source,
    })
}

/// Split a validation failure into the header classes and the rest.
pub(crate) fn classify(path: &Path, error: ValidationError) -> LoadError {
    match error {
        ValidationError::Format { found, expected } => LoadError::Format {
            path: path.to_owned(),
            found,
            expected,
        },
        ValidationError::Version { found } => LoadError::Version {
            path: path.to_owned(),
            found,
        },
        source => LoadError::Validation {
            path: path.to_owned(),
            source,
        },
    }
}

/// Serialize pretty and replace `path` atomically.
pub(crate) fn write<T: Serialize>(path: &Path, document: &T) -> Result<(), SaveError> {
    let mut bytes = serde_json::to_vec_pretty(document).map_err(|source| SaveError::Serialize {
        path: path.to_owned(),
        source,
    })?;
    bytes.push(b'\n');
    atomic::write(path, &bytes).map_err(|source| SaveError::Io {
        path: path.to_owned(),
        source,
    })
}
