//! The config template document: a standalone library bundle, never opened as a song.

use serde::{Deserialize, Serialize};

use super::library::Library;
use super::song::FORMAT_VERSION;

/// Marker for a template file.
pub const TEMPLATE_FORMAT: &str = "8bit-bgm-rat-config";

/// A `.bgmrat-config` template: copy-in/copy-out convenience, never linked to a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Template {
    pub format: String,
    pub version: u32,
    pub libraries: Library,
}

impl Template {
    /// A template around a library, stamped with this build's format and version.
    pub fn new(libraries: Library) -> Self {
        Self {
            format: TEMPLATE_FORMAT.into(),
            version: FORMAT_VERSION,
            libraries,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;

    #[test]
    fn template_round_trips_byte_identically() {
        let template = Template::new(builtin_library().unwrap());
        let first = serde_json::to_string_pretty(&template).unwrap();
        let parsed: Template = serde_json::from_str(&first).unwrap();
        let second = serde_json::to_string_pretty(&parsed).unwrap();
        assert_eq!(first, second);
        assert!(first.starts_with(
            "{\n  \"format\": \"8bit-bgm-rat-config\",\n  \"version\": 1,\n  \"libraries\": {"
        ));
        assert_eq!(parsed, template);
    }
}
