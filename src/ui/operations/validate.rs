//! Input validation shared by every operation entry point.
//!
//! Pattern names reuse the text-field charset the UI enforces
//! ([`TextField::pattern_name`]) so API-bound validation cannot drift from
//! what the dialogs accept. File names delegate to the neutral workspace
//! rules in [`crate::storage::validate_file_name`]: the dialogs' free-text
//! history means the creation charset alone would refuse names the app has
//! always accepted.

use super::super::widgets::{NAME_MAX_CHARS, TextField};
use super::types::OperationError;

fn validation_failed(message: impl Into<String>) -> OperationError {
    OperationError::ValidationFailed {
        message: message.into(),
    }
}

/// Shared name skeleton: non-blank, within the cap, and every character in
/// the field's charset. `edge_whitespace` additionally rejects leading or
/// trailing whitespace (file names, whose trimmed form is what gets joined
/// to the workspace path).
fn validate_name(
    name: &str,
    field: &TextField,
    what: &str,
    edge_whitespace: bool,
) -> Result<(), OperationError> {
    if name.trim().is_empty() {
        return Err(validation_failed(format!("{what} must not be empty")));
    }
    if edge_whitespace && name.trim() != name {
        return Err(validation_failed(format!(
            "{what} must not have leading or trailing whitespace"
        )));
    }
    if name.chars().count() > NAME_MAX_CHARS {
        return Err(validation_failed(format!(
            "{what} exceeds {NAME_MAX_CHARS} characters"
        )));
    }
    if !name.chars().all(|c| field.accepts(c)) {
        return Err(validation_failed(format!(
            "{what} contains characters outside the allowed charset"
        )));
    }
    Ok(())
}

/// Validate a workspace file name (no extension) before it is joined to the
/// workspace path, for both names being created (Save As, rename target)
/// and names referring to files already on disk (open, delete, rename
/// source). Song and template operations keep their historical song wording.
pub fn validate_file_name(name: &str) -> Result<(), OperationError> {
    crate::storage::validate_file_name(name, "song")
        .map_err(|error| validation_failed(error.message()))
}

/// Validate a pattern name: printable ASCII, 1..=[`NAME_MAX_CHARS`] chars,
/// not whitespace-only — the same charset the pattern-name field accepts.
pub fn validate_pattern_name(name: &str) -> Result<(), OperationError> {
    validate_name(name, &TextField::pattern_name(""), "pattern name", false)
}
