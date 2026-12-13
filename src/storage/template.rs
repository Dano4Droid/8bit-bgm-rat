//! Template load/save: standalone `<name>.bgmrat-config` library snapshots.
//!
//! A template is only ever a copy of a library. It records no path and no song id, and
//! loading or deleting it cannot change a song file.

use std::path::Path;

use crate::model::template::Template;
use crate::model::validation::validate_template;

use super::document;
use super::errors::{LoadError, SaveError};

/// Read, parse and validate a template file. Nothing is mutated on failure.
pub fn load_template(path: &Path) -> Result<Template, LoadError> {
    let template: Template = document::read(path)?;
    validate_template(&template).map_err(|error| document::classify(path, error))?;
    Ok(template)
}

/// Validate `template`, then replace `path` atomically with its canonical JSON.
pub fn save_template(path: &Path, template: &Template) -> Result<(), SaveError> {
    validate_template(template).map_err(|source| SaveError::Invalid {
        path: path.to_owned(),
        source,
    })?;
    document::write(path, template)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;
    use crate::storage::decoded_for_tests;
    use crate::storage::paths;

    fn template() -> Template {
        Template::new(builtin_library().unwrap())
    }

    #[test]
    fn template_saves_and_reloads_stably() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        let template = template();

        save_template(&path, &template).unwrap();
        let first = decoded_for_tests(&std::fs::read(&path).unwrap());
        assert_eq!(load_template(&path).unwrap(), template);

        save_template(&path, &load_template(&path).unwrap()).unwrap();
        assert_eq!(
            decoded_for_tests(&std::fs::read(&path).unwrap()),
            first,
            "the decoded payload is stable"
        );
        assert_eq!(load_template(&path).unwrap(), template);
    }

    #[test]
    fn template_saves_as_gzip_of_the_canonical_json() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        let template = template();

        save_template(&path, &template).unwrap();

        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
        let mut expected = serde_json::to_vec_pretty(&template).unwrap();
        expected.push(b'\n');
        assert_eq!(decoded_for_tests(&bytes), expected);
        assert_eq!(load_template(&path).unwrap(), template);
    }

    #[test]
    fn legacy_plain_json_template_loads_and_saves_compressed() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        let template = template();
        std::fs::write(&path, serde_json::to_vec_pretty(&template).unwrap()).unwrap();

        let loaded = load_template(&path).unwrap();
        assert_eq!(loaded, template);

        save_template(&path, &loaded).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
        assert_eq!(load_template(&path).unwrap(), template);
    }

    #[test]
    fn template_loads_standalone_with_no_song_present() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        save_template(&path, &template()).unwrap();

        assert!(paths::list_songs(directory.path()).unwrap().is_empty());
        assert_eq!(load_template(&path).unwrap(), template());
    }

    #[test]
    fn saving_a_template_writes_only_the_template_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        save_template(&path, &template()).unwrap();

        let templates = paths::list_templates(directory.path()).unwrap();
        let names: Vec<&str> = templates.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["Kit"]);
        assert!(paths::list_songs(directory.path()).unwrap().is_empty());
    }

    #[test]
    fn failed_atomic_write_leaves_the_previous_template_byte_identical() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Kit");
        save_template(&path, &template()).unwrap();
        let previous = std::fs::read(&path).unwrap();

        let mut temporary = path.as_os_str().to_owned();
        temporary.push(".tmp");
        std::fs::create_dir(&temporary).unwrap();

        let mut changed = template();
        changed.libraries.tones.clear();
        // The broken template is refused by validation before reaching the writer.
        assert!(matches!(
            save_template(&path, &changed),
            Err(SaveError::Invalid { .. })
        ));
        assert_eq!(std::fs::read(&path).unwrap(), previous);

        let mut valid = template();
        valid.libraries.presets.clear();
        assert!(matches!(
            save_template(&path, &valid),
            Err(SaveError::Io { .. })
        ));
        assert_eq!(std::fs::read(&path).unwrap(), previous);
    }

    #[test]
    fn malformed_and_invalid_templates_are_rejected_without_loading() {
        let directory = tempfile::tempdir().unwrap();
        let path = paths::template_path(directory.path(), "Broken");
        std::fs::write(&path, b"{}").unwrap();
        assert!(matches!(load_template(&path), Err(LoadError::Parse { .. })));

        let mut invalid = template();
        invalid.libraries.tones.clear();
        let mut changed = invalid.clone();
        changed.format = "not-a-template".into();
        std::fs::write(&path, serde_json::to_vec_pretty(&changed).unwrap()).unwrap();
        assert!(matches!(
            load_template(&path),
            Err(LoadError::Format { .. })
        ));

        std::fs::write(&path, serde_json::to_vec_pretty(&invalid).unwrap()).unwrap();
        assert!(matches!(
            load_template(&path),
            Err(LoadError::Validation { .. })
        ));
    }
}
