//! Song export: compile the open song and write `export/music.json`.
//!
//! File-output family: the write is the storage layer's atomic
//! temp+rename replacement, so a refused or failed export leaves any
//! previous file byte-identical. Export takes no undo snapshot, does not
//! mark the song dirty, and summarises on success. The Export page's
//! status line and last-export text stay in the UI wrapper.

use crate::storage::atomic;
use crate::tracker::compile::compile;

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::types::OperationError;

fn io(message: impl Into<String>) -> OperationError {
    OperationError::Io {
        message: message.into(),
    }
}

/// Compile the open song and atomically write `export/music.json`.
pub(crate) fn export_song(app: &mut App) -> Result<OperationOutput, OperationError> {
    let Some(song) = app.song.as_ref() else {
        return Err(validation_failed("open a song to export"));
    };
    if song.arrangement.is_empty() {
        return Err(validation_failed("arrangement has no slots"));
    }
    if song.patterns.is_empty() {
        return Err(validation_failed("pool has no patterns"));
    }
    let compiled = compile(song).map_err(|error| validation_failed(error.to_string()))?;
    let mut bytes = serde_json::to_vec_pretty(&compiled)
        .map_err(|error| io(format!("cannot serialize export: {error}")))?;
    bytes.push(b'\n');
    let export_dir = app.dir.join("export");
    std::fs::create_dir_all(&export_dir)
        .map_err(|error| io(format!("cannot create export directory: {error}")))?;
    atomic::write(&export_dir.join("music.json"), &bytes)
        .map_err(|error| io(format!("export failed: {error}")))?;
    Ok(OperationOutput::SongExported {
        bars: song.arrangement.len(),
        patterns: song.patterns.len(),
    })
}
