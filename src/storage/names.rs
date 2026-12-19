//! Neutral workspace file-name validation shared by every stored resource.
//!
//! Callers pass the resource label used in user-facing messages (`song`,
//! `sfx`, ...), so each module keeps its own wording without importing
//! another module's validation or error types.

use thiserror::Error;

/// Why a workspace file name cannot safely name one file inside the workspace.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
pub struct FileNameError {
    message: String,
}

impl FileNameError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// The full user-facing validation message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// The longest stem worth joining to a file extension on Windows (a
/// 255-byte path component minus the extension, counted in chars).
const FILE_NAME_MAX_CHARS: usize = 248;

/// Windows device names a file stem can never resolve to, matched on the
/// part before the first dot, case-insensitively.
const RESERVED_STEMS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validate a workspace file name (no extension) before it is joined to the
/// workspace path, for both names being created and names referring to files
/// already on disk. Messages use `resource_label` as the resource noun.
pub fn validate_file_name(name: &str, resource_label: &str) -> Result<(), FileNameError> {
    if name.trim().is_empty() {
        return Err(FileNameError::new(format!(
            "{resource_label} name must not be empty"
        )));
    }
    if name.trim() != name {
        return Err(FileNameError::new(format!(
            "{resource_label} name must not have leading or trailing whitespace"
        )));
    }
    if name == "." || name == ".." {
        return Err(FileNameError::new(format!(
            "{resource_label} name must not be a traversal component"
        )));
    }
    if name.contains(['/', '\\']) {
        return Err(FileNameError::new(format!(
            "{resource_label} name must not contain path separators"
        )));
    }
    if name.ends_with('.') {
        return Err(FileNameError::new(format!(
            "{resource_label} name must not end with a dot"
        )));
    }
    if name.chars().count() > FILE_NAME_MAX_CHARS {
        return Err(FileNameError::new(format!(
            "{resource_label} name exceeds {FILE_NAME_MAX_CHARS} characters"
        )));
    }
    if name
        .chars()
        .any(|c| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(FileNameError::new(format!(
            "{resource_label} name contains characters that are invalid in a file name"
        )));
    }
    let stem = name.split('.').next().unwrap_or_default();
    if RESERVED_STEMS
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return Err(FileNameError::new(format!(
            "{resource_label} name \"{name}\" is a reserved device name"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_messages_use_the_supplied_resource_label() {
        let long = "a".repeat(249);
        let cases = [
            ("", "widget name must not be empty"),
            ("   ", "widget name must not be empty"),
            (
                " leading",
                "widget name must not have leading or trailing whitespace",
            ),
            (
                "trailing ",
                "widget name must not have leading or trailing whitespace",
            ),
            ("..", "widget name must not be a traversal component"),
            (".", "widget name must not be a traversal component"),
            ("a/b", "widget name must not contain path separators"),
            (r"a\b", "widget name must not contain path separators"),
            ("trailingdot.", "widget name must not end with a dot"),
            (long.as_str(), "widget name exceeds 248 characters"),
            (
                "bad:name",
                "widget name contains characters that are invalid in a file name",
            ),
            (
                "bad*name",
                "widget name contains characters that are invalid in a file name",
            ),
            (
                "tab\tname",
                "widget name contains characters that are invalid in a file name",
            ),
            ("CON", "widget name \"CON\" is a reserved device name"),
            (
                "con.txt",
                "widget name \"con.txt\" is a reserved device name",
            ),
        ];
        for (name, message) in cases {
            let error = validate_file_name(name, "widget").expect_err("must reject");
            assert_eq!(error.message(), message, "{name:?}");
            assert_eq!(error.to_string(), message, "{name:?}");
        }
    }

    #[test]
    fn safe_workspace_names_pass() {
        for valid in ["Demo", "my.song", "café", "Song (1)", "a..b", "a"] {
            assert!(
                validate_file_name(valid, "widget").is_ok(),
                "{valid:?} must pass"
            );
        }
        let longest = "a".repeat(248);
        assert!(validate_file_name(&longest, "widget").is_ok());
    }
}
