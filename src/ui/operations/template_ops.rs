//! Library-template file operations and template application.
//!
//! Templates are standalone `<name>.bgmrat-config` library snapshots. The
//! file operations (list, create, rename, delete, save-from-song) validate
//! names before joining paths, write through the storage layer's atomic
//! path where the current code is atomic, and require the `overwrite` /
//! `confirm` flags instead of dialogs for destructive steps (the Configs
//! page keeps its inline refusal and confirm dialog as the UI surface).
//! Applying a template to the song is a document mutation: locked-chord
//! and reference validation first, then one undo snapshot and dirty,
//! exactly like the Configs page's Apply action. Stopping a running
//! library preview around an apply stays a handler/drain effect.

use std::fs;

use crate::model::template::Template;
use crate::storage::{
    LoadError, list_templates as scan_templates, load_template, save_template, template_path,
};

use super::super::app::App;
use super::super::configs::ConfigRow;
use super::super::library::{LOCKED_MESSAGE, replacement_edits_progressions};
use super::outputs::OperationOutput;
use super::outputs_app::AppOutput;
use super::support::{io_error, open_song, open_song_mut, same_file, validation_failed};
use super::types::{ConfirmFlags, ConfirmationKind, OperationError, require_confirmation};
use super::validate::validate_file_name;

fn template_not_found(name: &str) -> OperationError {
    OperationError::NotFound {
        resource: format!("template \"{name}\""),
    }
}

/// Every template file in the workspace with its library counts, exactly
/// as the Configs table lists them (an unreadable template counts "-").
pub(crate) fn list_templates(app: &App) -> Result<OperationOutput, OperationError> {
    let mut rows = Vec::new();
    if let Ok(entries) = scan_templates(&app.dir) {
        for entry in entries {
            let path = template_path(&app.dir, &entry.name);
            let counts = load_template(&path).map_or_else(
                |_| "-".to_owned(),
                |template| {
                    let libraries = template.libraries;
                    format!(
                        "{}/{}/{}/{}/{}/{}/{}",
                        libraries.presets.len(),
                        libraries.chords.len(),
                        libraries.bass.len(),
                        libraries.drums.len(),
                        libraries.rhythms.len(),
                        libraries.tones.len(),
                        libraries.instruments.len()
                    )
                },
            );
            rows.push(ConfigRow {
                name: entry.name,
                counts,
                modified: entry.modified,
            });
        }
    }
    Ok(OperationOutput::App(AppOutput::TemplateList(rows)))
}

/// Write `library` as template `name` through the atomic save-template
/// path, behind the overwrite flag for an existing target.
fn write_template(
    app: &App,
    name: &str,
    flags: &ConfirmFlags,
    library: crate::model::library::Library,
) -> Result<OperationOutput, OperationError> {
    let path = template_path(&app.dir, name);
    let overwritten = path.exists();
    if overwritten {
        require_confirmation(
            ConfirmationKind::Overwrite,
            flags,
            format!("a template named {name} already exists"),
        )?;
    }
    let template = Template::new(library);
    save_template(&path, &template).map_err(|error| io_error(error.to_string()))?;
    Ok(OperationOutput::App(AppOutput::TemplateSaved {
        name: name.to_owned(),
        overwritten,
    }))
}

/// Create a template holding the built-in library snapshot under `name`.
/// An existing file needs the `overwrite` flag to be replaced.
pub(crate) fn create_template(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    write_template(app, name, flags, app.builtin.as_ref().clone())
}

/// Rename the template file `name` to `new_name`. Renaming onto an
/// existing target needs the `overwrite` flag; the same-name rename is a
/// no-op. File-only: no song state is touched.
pub(crate) fn rename_template(
    app: &mut App,
    name: &str,
    new_name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    validate_file_name(new_name)?;
    let source = template_path(&app.dir, name);
    let target = template_path(&app.dir, new_name);
    if !source.is_file() {
        return Err(template_not_found(name));
    }
    if name == new_name {
        return Ok(OperationOutput::App(AppOutput::TemplateRenamed {
            previous_name: name.to_owned(),
            name: new_name.to_owned(),
            changed: false,
        }));
    }
    // A case-only rename targets the source itself on the
    // case-insensitive workspace filesystem (the canonical paths match,
    // for ASCII and non-ASCII spellings alike): rename directly, with
    // no overwrite gate and never a remove of the source first — exactly
    // the `rename_song` carve-out.
    if same_file(&source, &target) {
        fs::rename(&source, &target)
            .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
        return Ok(OperationOutput::App(AppOutput::TemplateRenamed {
            previous_name: name.to_owned(),
            name: new_name.to_owned(),
            changed: true,
        }));
    }
    if target.exists() {
        require_confirmation(
            ConfirmationKind::Overwrite,
            flags,
            format!("a template named {new_name} already exists"),
        )?;
        fs::remove_file(&target)
            .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
    }
    fs::rename(&source, &target)
        .map_err(|error| io_error(format!("cannot rename {name}: {error}")))?;
    Ok(OperationOutput::App(AppOutput::TemplateRenamed {
        previous_name: name.to_owned(),
        name: new_name.to_owned(),
        changed: true,
    }))
}

/// Delete the template file `name`; always requires the `confirm` flag.
pub(crate) fn delete_template(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    require_confirmation(
        ConfirmationKind::Confirm,
        flags,
        format!("deleting template \"{name}\" requires confirmation"),
    )?;
    let path = template_path(&app.dir, name);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(template_not_found(name));
        }
        Err(error) => return Err(io_error(format!("cannot delete {name}: {error}"))),
    }
    Ok(OperationOutput::App(AppOutput::TemplateDeleted {
        name: name.to_owned(),
    }))
}

/// Write the open song's current library over the template `name` through
/// the atomic (and validating) save-template path. An existing target
/// needs the `overwrite` flag.
pub(crate) fn save_template_from_song(
    app: &mut App,
    name: &str,
    flags: &ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    let libraries = open_song(app)?.libraries.clone();
    write_template(app, name, flags, libraries)
}

/// Apply template `name`'s library to the open song after validating
/// every reference. One undo snapshot, then the library swap, the audio
/// library refresh and dirty marking — the Configs page's Apply action.
pub(crate) fn apply_template(app: &mut App, name: &str) -> Result<OperationOutput, OperationError> {
    validate_file_name(name)?;
    let path = template_path(&app.dir, name);
    let template = load_template(&path).map_err(|error| match &error {
        LoadError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
            template_not_found(name)
        }
        _ => io_error(error.to_string()),
    })?;
    if replacement_edits_progressions(app, &template.libraries.chords) {
        return Err(OperationError::Forbidden {
            message: LOCKED_MESSAGE.to_owned(),
        });
    }
    let song = open_song(app)?;
    super::super::library::references::apply_compatible(song, &template.libraries)
        .map_err(validation_failed)?;
    app.push_undo();
    let library = template.libraries.clone();
    open_song_mut(app)?.libraries = library.clone();
    app.audio.set_library(&library);
    app.mark_edited();
    Ok(OperationOutput::App(AppOutput::TemplateApplied {
        name: name.to_owned(),
    }))
}
