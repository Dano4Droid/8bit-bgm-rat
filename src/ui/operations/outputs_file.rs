//! The song-file outputs (new, open, save, save-as, rename, delete),
//! nested under [`super::outputs`] as [`super::OperationOutput::File`]
//! so the flat output enum file stays within its size ceiling. The
//! summary rule lives here with the variants.

/// One song-file operation result.
#[derive(Debug, Clone, PartialEq)]
pub enum FileOutput {
    SongCreated,
    SongOpened {
        name: String,
    },
    SongSaved {
        name: String,
    },
    SongSavedAs {
        previous_name: Option<String>,
        name: String,
        /// Internal summary-routing marker: true only for a
        /// brand-new-target carried Save As, whose summary records
        /// live into the carried target instead of the previous song.
        /// Never serialized into the API response.
        carried: bool,
    },
    /// A song file was renamed (`was_open`: the binding followed).
    SongRenamed {
        previous_name: String,
        name: String,
        changed: bool,
        was_open: bool,
    },
    /// A song file was deleted; `was_open` says the open binding was
    /// cleared and the document left untitled.
    SongDeleted {
        name: String,
        was_open: bool,
    },
}

impl FileOutput {
    /// The concise history summary, mirroring [`super::OperationOutput::summary`].
    pub fn summary(&self) -> Option<String> {
        match self {
            Self::SongCreated => Some("Created a new song".to_owned()),
            Self::SongOpened { name } => Some(format!("Opened song \"{name}\"")),
            Self::SongSaved { name } => Some(format!("Saved song \"{name}\"")),
            Self::SongSavedAs { name, .. } => Some(format!("Saved song as \"{name}\"")),
            Self::SongRenamed {
                previous_name,
                name,
                changed,
                ..
            } => changed.then(|| format!("Renamed song \"{previous_name}\" to \"{name}\"")),
            Self::SongDeleted { name, .. } => Some(format!("Deleted song \"{name}\"")),
        }
    }
}
