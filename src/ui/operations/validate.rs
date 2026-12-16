//! Input validation shared by every operation entry point.
//!
//! The charsets are the text-field ones the UI already enforces
//! ([`TextField::name`] for file names, [`TextField::pattern_name`] for
//! pattern names), reused here so API-bound validation cannot drift from
//! what the dialogs accept.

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

/// Validate a workspace file name (no extension), for the file operations a
/// later slice exposes: the shared name charset (ASCII letters/digits,
/// space, `-`, `_`), 1..=[`NAME_MAX_CHARS`] chars, no surrounding
/// whitespace. Separators, traversal and dots never pass the charset, so a
/// validated name joined to the workspace stays inside it.
pub fn validate_file_name(name: &str) -> Result<(), OperationError> {
    validate_name(name, &TextField::name(""), "file name", true)
}

/// Validate a pattern name: printable ASCII, 1..=[`NAME_MAX_CHARS`] chars,
/// not whitespace-only — the same charset the pattern-name field accepts.
pub fn validate_pattern_name(name: &str) -> Result<(), OperationError> {
    validate_name(name, &TextField::pattern_name(""), "pattern name", false)
}
