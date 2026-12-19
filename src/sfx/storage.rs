//! SFX workspace storage entry points.

use crate::storage::{FileNameError, validate_file_name};

/// Validate an SFX document name with SFX-specific wording.
pub fn validate_name(name: &str) -> Result<(), FileNameError> {
    validate_file_name(name, "sfx")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfx_names_use_sfx_wording_for_every_rule() {
        let long = "a".repeat(249);
        let cases = [
            ("", "sfx name must not be empty"),
            ("   ", "sfx name must not be empty"),
            (
                " leading",
                "sfx name must not have leading or trailing whitespace",
            ),
            (
                "trailing ",
                "sfx name must not have leading or trailing whitespace",
            ),
            ("..", "sfx name must not be a traversal component"),
            (".", "sfx name must not be a traversal component"),
            ("a/b", "sfx name must not contain path separators"),
            (r"a\b", "sfx name must not contain path separators"),
            ("trailingdot.", "sfx name must not end with a dot"),
            (long.as_str(), "sfx name exceeds 248 characters"),
            (
                "bad:name",
                "sfx name contains characters that are invalid in a file name",
            ),
            (
                "bad*name",
                "sfx name contains characters that are invalid in a file name",
            ),
            (
                "tab\tname",
                "sfx name contains characters that are invalid in a file name",
            ),
            ("CON", "sfx name \"CON\" is a reserved device name"),
            ("con.txt", "sfx name \"con.txt\" is a reserved device name"),
        ];
        for (name, message) in cases {
            let error = validate_name(name).expect_err("must reject");
            assert_eq!(error.message(), message, "{name:?}");
        }
    }

    #[test]
    fn safe_sfx_names_pass() {
        for valid in ["sting", "my.sfx", "café", "Sound (1)", "a..b", "a"] {
            assert!(validate_name(valid).is_ok(), "{valid:?} must pass");
        }
    }
}
