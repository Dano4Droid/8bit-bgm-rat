//! Song load/save: self-contained `<name>.bgmrat` documents.
//!
//! A song carries its whole library, so a successfully loaded file never depends on
//! another file. Load parses and validates before the caller swaps state; save
//! validates first and then replaces the target atomically.

use std::path::Path;

use crate::model::song::Song;
use crate::model::validation::validate_song;

use super::document;
use super::errors::{LoadError, SaveError};

/// Read, parse and validate a song file. Nothing is mutated on failure.
pub fn load_song(path: &Path) -> Result<Song, LoadError> {
    let song: Song = document::read(path)?;
    validate_song(&song).map_err(|error| document::classify(path, error))?;
    Ok(song)
}

/// Validate `song`, then replace `path` atomically with its canonical JSON.
pub fn save_song(path: &Path, song: &Song) -> Result<(), SaveError> {
    validate_song(song).map_err(|source| SaveError::Invalid {
        path: path.to_owned(),
        source,
    })?;
    document::write(path, song)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;
    use crate::model::layout::Layout;
    use crate::model::note::LaneNote;
    use crate::model::song::{
        FORMAT_VERSION, PATTERN_STEPS, Pattern, Playback, SONG_FORMAT, SongGenerator, SongMetadata,
    };
    use crate::model::step::{LaneStep, Meter, Step};
    use crate::storage::paths;
    use crate::storage::{decode_for_tests, encode_for_tests};

    fn generator() -> SongGenerator {
        SongGenerator {
            preset: Some(0),
            seed: 123456789,
            bars: 8,
            share_identical: true,
            speed: 216,
            meter: Meter::COMMON,
            step: 16,
            chord: 0,
            bass: 4,
            bass_quantize: 14,
            bass_final_bar: 8,
            drums: 4,
            drums_final_bar: 4,
            melo_tone: 11,
            sub_tone: 11,
            melo_lowest_note: 28,
            melo_density: 2,
            melo_use16: true,
            transpose: 0,
            layout: Layout::SUB_DRUMS,
        }
    }

    fn song() -> Song {
        let mut steps = vec![Step::empty(); PATTERN_STEPS];
        steps[0].melody = LaneStep {
            note: LaneNote::Pitch(36),
            tone: Some(11),
            volume: Some(6),
            gate: Some(14),
        };
        Song {
            format: SONG_FORMAT.into(),
            version: FORMAT_VERSION,
            libraries: builtin_library().unwrap(),
            metadata: SongMetadata {
                title: "Demo".into(),
                ..SongMetadata::default()
            },
            generator: generator(),
            patterns: vec![Pattern {
                id: 0,
                name: "Verse".into(),
                chord_spans: Vec::new(),
                layout: None,
                origin: None,
                steps,
            }],
            arrangement: vec![0],
            playback: Playback::default(),
        }
    }

    fn directory() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn raw_write(path: &Path, song: &Song) {
        std::fs::write(path, serde_json::to_vec_pretty(song).unwrap()).unwrap();
    }

    /// Run a load that must fail and return the error.
    fn refused_load(path: &Path) -> LoadError {
        match load_song(path) {
            Ok(_) => panic!("{} unexpectedly loaded", path.display()),
            Err(error) => error,
        }
    }

    #[test]
    fn song_saves_and_reloads_stably() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        let song = song();

        save_song(&path, &song).unwrap();
        let first = decode_for_tests(&std::fs::read(&path).unwrap());
        let loaded = load_song(&path).unwrap();
        assert_eq!(loaded, song);

        save_song(&path, &loaded).unwrap();
        assert_eq!(
            decode_for_tests(&std::fs::read(&path).unwrap()),
            first,
            "the decoded payload is stable"
        );
        assert_eq!(load_song(&path).unwrap(), song);
    }

    #[test]
    fn song_saves_as_gzip_of_the_canonical_json() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        let song = song();

        save_song(&path, &song).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
        let mut expected = serde_json::to_vec_pretty(&song).unwrap();
        expected.push(b'\n');
        assert_eq!(decode_for_tests(&bytes), expected);
        assert_eq!(load_song(&path).unwrap(), song);
    }

    #[test]
    fn legacy_plain_json_song_loads_and_saves_compressed() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        let song = song();
        raw_write(&path, &song);

        let loaded = load_song(&path).unwrap();
        assert_eq!(loaded, song);

        save_song(&path, &loaded).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
        assert_eq!(load_song(&path).unwrap(), song);
    }

    #[test]
    fn song_file_embeds_the_whole_library() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        save_song(&path, &song()).unwrap();

        let bytes = decode_for_tests(&std::fs::read(&path).unwrap());
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"libraries\": {"));
        let loaded = load_song(&path).unwrap();
        assert_eq!(loaded.libraries, builtin_library().unwrap());
        assert_eq!(loaded.libraries.tones.len(), 16);
    }

    #[test]
    fn failed_atomic_write_leaves_the_previous_song_byte_identical() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        let original = song();
        save_song(&path, &original).unwrap();
        let previous = std::fs::read(&path).unwrap();

        // A directory at the temporary path forces the write step to fail.
        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        std::fs::create_dir(&temporary).unwrap();

        let mut changed = original.clone();
        changed.metadata.title = "Changed".into();
        assert!(matches!(
            save_song(&path, &changed),
            Err(SaveError::Io { .. })
        ));

        assert_eq!(std::fs::read(&path).unwrap(), previous);
        assert_eq!(load_song(&path).unwrap(), original);
    }

    #[test]
    fn save_refuses_an_empty_tone_library_and_writes_nothing() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Demo");
        let mut broken = song();
        broken.libraries.tones.clear();

        assert!(matches!(
            save_song(&path, &broken),
            Err(SaveError::Invalid { .. })
        ));
        assert!(!path.exists());
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Missing");
        assert!(matches!(refused_load(&path), LoadError::Io { .. }));
    }

    #[test]
    fn malformed_json_is_a_parse_error() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Broken");
        std::fs::write(&path, b"not json").unwrap();
        assert!(matches!(refused_load(&path), LoadError::Parse { .. }));
    }

    #[test]
    fn wrong_format_is_reported_separately() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Wrong");
        let mut broken = song();
        broken.format = "something-else".into();
        raw_write(&path, &broken);

        assert!(matches!(
            refused_load(&path),
            LoadError::Format {
                expected: SONG_FORMAT,
                ..
            }
        ));
    }

    #[test]
    fn wrong_version_is_reported_separately() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Old");
        let mut broken = song();
        broken.version = FORMAT_VERSION + 1;
        raw_write(&path, &broken);

        assert!(matches!(
            refused_load(&path),
            LoadError::Version { found, .. } if found == FORMAT_VERSION + 1
        ));
    }

    #[test]
    fn invalid_document_is_a_validation_error() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Empty");
        let mut broken = song();
        broken.libraries.tones.clear();
        raw_write(&path, &broken);

        assert!(matches!(refused_load(&path), LoadError::Validation { .. }));
    }

    #[test]
    fn gzipped_invalid_document_is_still_a_validation_error() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Empty");
        let mut broken = song();
        broken.libraries.tones.clear();
        let json = serde_json::to_vec_pretty(&broken).unwrap();
        std::fs::write(&path, encode_for_tests(&json)).unwrap();

        assert!(matches!(refused_load(&path), LoadError::Validation { .. }));
    }

    #[test]
    fn dangling_pattern_reference_is_rejected() {
        let directory = directory();
        let path = paths::song_path(directory.path(), "Dangling");
        let mut broken = song();
        broken.arrangement = vec![7];
        raw_write(&path, &broken);

        assert!(matches!(
            load_song(&path),
            Err(LoadError::Validation { .. })
        ));
    }
}
