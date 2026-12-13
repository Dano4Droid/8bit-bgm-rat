//! Container-level load behaviour: bad gzip streams are refused by the public
//! template loader before any parsing or validation happens.

use std::io::Write;
use std::path::Path;

use super::{LoadError, load_template, save_template, template_path};
use crate::model::defaults::builtin_library;
use crate::model::template::Template;

/// The decoded payload ceiling the app enforces.
const CAP: usize = 64 * 1024 * 1024;

fn template() -> Template {
    Template::new(builtin_library().unwrap())
}

/// A template saved through the production writer.
fn saved(directory: &Path) -> std::path::PathBuf {
    let path = template_path(directory, "Kit");
    save_template(&path, &template()).unwrap();
    path
}

/// Write a gzip member whose decoded payload is emitted by `fill`.
fn write_gzip(path: &Path, fill: impl FnOnce(&mut flate2::write::GzEncoder<std::fs::File>)) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    fill(&mut encoder);
    encoder.finish().unwrap();
}

fn assert_decompress(path: &Path) {
    let error = match load_template(path) {
        Ok(_) => panic!("{} unexpectedly loaded", path.display()),
        Err(error) => error,
    };
    assert!(matches!(error, LoadError::Decompress { .. }), "{error:?}");
    let expected = format!("cannot decompress {}", path.display());
    assert!(error.to_string().starts_with(&expected), "{error}");
}

#[test]
fn a_corrupt_gzip_stream_is_a_decompression_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = saved(directory.path());
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    std::fs::write(&path, bytes).unwrap();

    assert_decompress(&path);
}

#[test]
fn a_truncated_gzip_stream_is_a_decompression_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = saved(directory.path());
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.truncate(bytes.len() - 4);
    std::fs::write(&path, bytes).unwrap();

    assert_decompress(&path);
}

#[test]
fn trailing_bytes_after_the_member_are_a_decompression_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = saved(directory.path());
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(b"junk");
    std::fs::write(&path, bytes).unwrap();

    assert_decompress(&path);
}

#[test]
fn a_stream_past_the_cap_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = template_path(directory.path(), "Huge");
    let mut remaining = CAP + 1;
    write_gzip(&path, |encoder| {
        let chunk = [0u8; 64 * 1024];
        while remaining > 0 {
            let count = remaining.min(chunk.len());
            encoder.write_all(&chunk[..count]).unwrap();
            remaining -= count;
        }
    });

    assert_decompress(&path);
}

#[test]
fn a_stream_at_the_cap_still_loads() {
    let json = serde_json::to_vec_pretty(&template()).unwrap();
    assert!(json.len() < CAP);
    let mut remaining = CAP - json.len();
    let directory = tempfile::tempdir().unwrap();
    let path = template_path(directory.path(), "Full");
    write_gzip(&path, |encoder| {
        encoder.write_all(&json).unwrap();
        let spaces = [b' '; 8192];
        while remaining > 0 {
            let count = remaining.min(spaces.len());
            encoder.write_all(&spaces[..count]).unwrap();
            remaining -= count;
        }
    });

    assert_eq!(load_template(&path).unwrap(), template());
}

#[test]
fn a_valid_gzip_of_non_json_is_still_a_parse_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = template_path(directory.path(), "Text");
    write_gzip(&path, |encoder| encoder.write_all(b"not json").unwrap());

    assert!(matches!(load_template(&path), Err(LoadError::Parse { .. })));
}

#[test]
fn a_valid_gzip_of_invalid_template_data_is_a_validation_error() {
    let directory = tempfile::tempdir().unwrap();
    let path = template_path(directory.path(), "Empty");
    let mut broken = template();
    broken.libraries.tones.clear();
    let json = serde_json::to_vec_pretty(&broken).unwrap();
    std::fs::write(&path, super::encode_for_tests(&json)).unwrap();

    assert!(matches!(
        load_template(&path),
        Err(LoadError::Validation { .. })
    ));
}
