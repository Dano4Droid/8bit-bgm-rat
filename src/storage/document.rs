//! Shared document load/save plumbing: decode the on-disk container, parse bytes,
//! classify header failures, serialize canonically and hand the bytes to the atomic
//! writer.
//!
//! Song and template files are one gzip stream of the canonical JSON document. The
//! encoding is chosen by the magic bytes on load, so plain-JSON files written before
//! compression keep loading; every save writes the compressed form.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use flate2::Compression;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::model::validation::ValidationError;

use super::atomic;
use super::errors::{LoadError, SaveError};

const GZIP_MAGIC: &[u8] = &[0x1f, 0x8b];

/// Read and parse a document. Structural validation belongs to the caller.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<T, LoadError> {
    let bytes = fs::read(path).map_err(|source| LoadError::Io {
        path: path.to_owned(),
        source,
    })?;
    let json = if bytes.starts_with(GZIP_MAGIC) {
        decode(&bytes).map_err(|source| LoadError::Io {
            path: path.to_owned(),
            source,
        })?
    } else {
        bytes
    };
    serde_json::from_slice(&json).map_err(|source| LoadError::Parse {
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

/// Serialize pretty, compress, and replace `path` atomically.
pub(crate) fn write<T: Serialize>(path: &Path, document: &T) -> Result<(), SaveError> {
    let mut json = serde_json::to_vec_pretty(document).map_err(|source| SaveError::Serialize {
        path: path.to_owned(),
        source,
    })?;
    json.push(b'\n');
    // Encoding into memory cannot fail in practice, but it reports an io::Error; keep
    // it in the existing IO class rather than adding a save-error variant.
    let bytes = encode(&json).map_err(|source| SaveError::Io {
        path: path.to_owned(),
        source,
    })?;
    atomic::write(path, &bytes).map_err(|source| SaveError::Io {
        path: path.to_owned(),
        source,
    })
}

/// One gzip member: no file name, no comment, a zero modification time.
fn encode(json: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = flate2::GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::new(9));
    encoder.write_all(json)?;
    encoder.finish()
}

/// Decode a single gzip member.
fn decode(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(bytes).read_to_end(&mut decoded)?;
    Ok(decoded)
}

/// Test-only: decode a saved document through the production decoder, so format
/// tests exercise the same container path the app uses.
#[cfg(test)]
pub(crate) fn decode_for_tests(bytes: &[u8]) -> Vec<u8> {
    decode(bytes).expect("a saved document is one gzip stream")
}
