//! The song-duration read (R1): the shared play-range measurement exposed as
//! its own operation. `analyze_song` reports the same object.

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{open_song, validation_failed};
use super::types::OperationError;

/// Read the open song's duration over its play range. Side-effect free:
/// no snapshot, no dirty marking, no summary.
///
/// Guards, in order: no open song answers `not_found`; an empty
/// arrangement answers `validation_failed` (never a 0.0 measurement);
/// an inconsistent play range answers `validation_failed` before any
/// offset indexing; a song that does not compile answers
/// `validation_failed` naming the compile failure, with no estimate.
pub(crate) fn get_song_duration(app: &App) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let facts = app
        .derived()
        .duration(song, app.document_revision())
        .map_err(validation_failed)?;
    Ok(OperationOutput::SongDuration(facts))
}
