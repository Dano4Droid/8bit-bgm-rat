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

/// Decoded payload ceiling. A stream that would produce more is refused as soon as
/// one byte past the ceiling appears, so the whole payload is never buffered.
pub(crate) const MAX_DECODED: usize = 64 * 1024 * 1024;

/// Read and parse a document. Structural validation belongs to the caller.
pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> Result<T, LoadError> {
    let bytes = fs::read(path).map_err(|source| LoadError::Io {
        path: path.to_owned(),
        source,
    })?;
    let json = if bytes.starts_with(GZIP_MAGIC) {
        decode(&bytes).map_err(|source| LoadError::Decompress {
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

/// Decode exactly one gzip member, refusing trailing data and an oversized payload.
fn decode(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    // The bufread decoder leaves bytes after the member in the underlying reader,
    // which is what makes the trailing-data check possible.
    let mut decoder = flate2::bufread::GzDecoder::new(bytes);
    let mut decoded = Vec::new();
    // Stop one byte past the ceiling: a larger stream is refused without reading it.
    (&mut decoder)
        .take(MAX_DECODED as u64 + 1)
        .read_to_end(&mut decoded)?;
    if decoded.len() > MAX_DECODED {
        return Err(invalid_data("decompressed document exceeds 64 MiB"));
    }
    if !decoder.into_inner().is_empty() {
        return Err(invalid_data("trailing data after the gzip stream"));
    }
    Ok(decoded)
}

/// A decode failure that is not reported by the gzip decoder itself.
fn invalid_data(message: &'static str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message)
}

/// Test-only: decode a saved document through the production decoder, so format
/// tests exercise the same container path the app uses.
#[cfg(test)]
pub(crate) fn decode_for_tests(bytes: &[u8]) -> Vec<u8> {
    decode(bytes).expect("a saved document is one gzip stream")
}

/// Test-only: encode arbitrary bytes as the kind of member the app writes, so
/// container tests can build valid and malformed streams around real payloads.
#[cfg(test)]
pub(crate) fn encode_for_tests(bytes: &[u8]) -> Vec<u8> {
    encode(bytes).expect("encoding into memory cannot fail")
}
