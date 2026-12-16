//! Input validation shared by every operation entry point.
//!
//! Pattern names reuse the text-field charset the UI enforces
//! ([`TextField::pattern_name`]) so API-bound validation cannot drift from
//! what the dialogs accept. File names use the safety rules in
//! [`validate_file_name`]: the dialogs' free-text history means the
//! creation charset alone would refuse names the app has always accepted.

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

/// The longest song stem worth joining to `.bgmrat` on Windows (a 255-byte
/// path component minus the extension, counted in chars).
const FILE_NAME_MAX_CHARS: usize = 248;

/// Windows device names a file stem can never resolve to, matched on the
/// part before the first dot, case-insensitively.
const RESERVED_STEMS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validate a workspace file name (no extension) before it is joined to the
/// workspace path, for both names being created (Save As, rename target)
/// and names referring to files already on disk (open, delete, rename
/// source).
///
/// Ticket 02 first delivered this as the strict text-field name charset
/// (ASCII letters/digits, space, `-`, `_`, at most 64 chars). Ticket 04
/// generalized it: the Save As prompt historically accepted free text, so
/// dotted, parenthesized, non-ASCII and over-64 stems are accepted song
/// names in the wild and must keep working — for creation and for files
/// already listed from disk alike. What must never pass is anything that
/// escapes the workspace or cannot name one file on Windows: separators,
/// traversal components, control or Windows-forbidden characters, a
/// trailing dot, device names, surrounding whitespace, or an overlong stem.
pub fn validate_file_name(name: &str) -> Result<(), OperationError> {
    if name.trim().is_empty() {
        return Err(validation_failed("song name must not be empty"));
    }
    if name.trim() != name {
        return Err(validation_failed(
            "song name must not have leading or trailing whitespace",
        ));
    }
    if name == "." || name == ".." {
        return Err(validation_failed(
            "song name must not be a traversal component",
        ));
    }
    if name.contains(['/', '\\']) {
        return Err(validation_failed(
            "song name must not contain path separators",
        ));
    }
    if name.ends_with('.') {
        return Err(validation_failed("song name must not end with a dot"));
    }
    if name.chars().count() > FILE_NAME_MAX_CHARS {
        return Err(validation_failed(format!(
            "song name exceeds {FILE_NAME_MAX_CHARS} characters"
        )));
    }
    if name
        .chars()
        .any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(validation_failed(
            "song name contains characters that are invalid in a file name",
        ));
    }
    let stem = name.split('.').next().unwrap_or_default();
    if RESERVED_STEMS
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return Err(validation_failed(format!(
            "song name \"{name}\" is a reserved device name"
        )));
    }
    Ok(())
}

/// Validate a pattern name: printable ASCII, 1..=[`NAME_MAX_CHARS`] chars,
/// not whitespace-only — the same charset the pattern-name field accepts.
pub fn validate_pattern_name(name: &str) -> Result<(), OperationError> {
    validate_name(name, &TextField::pattern_name(""), "pattern name", false)
}
