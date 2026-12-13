//! File persistence for songs, templates and settings.
//!
//! Every write goes through [`atomic`]'s `write <path>.tmp` then rename, so a failure
//! leaves the previous file byte-identical. Every load parses and validates a whole
//! document before returning it, so a caller can swap state only on `Ok`.
//!
//! The store owns no global state: paths are parameters, and tests use temp
//! directories instead of changing the process directory.

pub(crate) mod atomic;
mod document;
mod errors;
mod paths;
mod settings;
mod song;
mod template;

pub use errors::{LoadError, SaveError};
pub use paths::{
    FileEntry, SETTINGS_FILE_NAME, SONG_EXTENSION, TEMPLATE_EXTENSION, list_songs, list_templates,
    song_path, template_path,
};
pub use settings::SettingsStore;
pub use song::{load_song, save_song};
pub use template::{load_template, save_template};

/// Test-only: the decoded payload of a saved document file.
#[cfg(test)]
pub(crate) fn decoded_for_tests(bytes: &[u8]) -> Vec<u8> {
    use std::io::Read;

    let mut decoded = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .read_to_end(&mut decoded)
        .expect("a saved document is one gzip stream");
    decoded
}
