//! The playback, settings, template, export and open-song document
//! read outputs (tickets 07 and 13),
//! nested under [`super::outputs`] as [`super::OperationOutput::App`] so
//! the flat output enum file stays within its size ceiling. The summary
//! rule lives here with the variants: app-state and read outputs never
//! summarise; looping, template and export mutations summarise on
//! change/success.

use crate::model::song::Song;

use super::super::configs::ConfigRow;
use super::super::playback::PlaybackKind;

/// One playback/settings/template/export operation result.
#[derive(Debug, Clone, PartialEq)]
pub enum AppOutput {
    /// A transport started (song or tracker loop).
    PlaybackStarted { kind: PlaybackKind },
    /// A transport was stopped; `previous` is what stop found running.
    PlaybackStopped { previous: PlaybackKind },
    /// The transport read: kind plus the song's stored looping flag.
    PlaybackState {
        kind: PlaybackKind,
        looping: Option<bool>,
    },
    /// The song looping flag after a set; `changed` is false on a no-op.
    SongLoopingUpdated { looping: bool, changed: bool },
    /// The app settings read: the current input octave.
    SettingsSnapshot { input_octave: u8 },
    /// The open song document read: the saved-file binding (`None` when
    /// untitled), the dirty flag and the whole live song document.
    SongDocument {
        filename: Option<String>,
        dirty: bool,
        document: Song,
    },
    /// The input octave after a set; `changed` is false on a no-op.
    InputOctaveSet { input_octave: u8, changed: bool },
    /// Every template file with its counts (the Configs table rows).
    TemplateList(Vec<ConfigRow>),
    /// A template file was written; `overwritten` on a replacement.
    TemplateSaved { name: String, overwritten: bool },
    /// A template file was renamed; `changed` is false on a no-op.
    TemplateRenamed {
        previous_name: String,
        name: String,
        changed: bool,
    },
    /// A template file was deleted.
    TemplateDeleted { name: String },
    /// A template's library was applied to the open song.
    TemplateApplied { name: String },
    /// The song was exported to `export/music.json`.
    SongExported { bars: usize, patterns: usize },
    /// The undo stack was popped and its snapshot restored. Never
    /// summarises: the wire summary ("Undid last operation") is an
    /// encoder literal, so API undo records no chat-history entry.
    UndoPerformed,
    /// The redo stack was popped and its snapshot reapplied. Never
    /// summarises, for the same reason as [`Self::UndoPerformed`].
    RedoPerformed,
}

impl AppOutput {
    /// The concise history summary, mirroring [`super::OperationOutput::summary`].
    pub fn summary(&self) -> Option<String> {
        match self {
            Self::PlaybackStarted { .. }
            | Self::PlaybackStopped { .. }
            | Self::PlaybackState { .. }
            | Self::SettingsSnapshot { .. }
            | Self::SongDocument { .. }
            | Self::InputOctaveSet { .. }
            | Self::TemplateList(_)
            | Self::UndoPerformed
            | Self::RedoPerformed => None,
            Self::SongLoopingUpdated { looping, changed } => changed.then(|| {
                format!(
                    "Turned song looping {}",
                    if *looping { "on" } else { "off" }
                )
            }),
            Self::TemplateSaved { name, .. } => Some(format!("Saved template \"{name}\"")),
            Self::TemplateRenamed {
                previous_name,
                name,
                changed,
            } => changed.then(|| format!("Renamed template \"{previous_name}\" to \"{name}\"")),
            Self::TemplateDeleted { name } => Some(format!("Deleted template \"{name}\"")),
            Self::TemplateApplied { name } => Some(format!("Applied template \"{name}\"")),
            Self::SongExported { .. } => Some("Exported song to export/music.json".to_owned()),
        }
    }
}
