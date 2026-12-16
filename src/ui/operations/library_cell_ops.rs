//! Library grid writes: bass cells, drum cells/rows and rhythm cells.
//! Each write snapshots only when the cell actually changes, exactly
//! like the page grid handlers always did.

use crate::model::bass::{BASS_DEGREE_MAX, PATTERN_CELLS};
use crate::model::drum::{DRUM_CELLS, DrumRow};
use crate::model::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN};
use crate::model::rhythm::{RHYTHM_STEPS, RhythmCell};

use super::super::app::App;
use super::library_ops::item_index;
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{open_song, open_song_mut};
use super::types::{LibraryKind, OperationError};

fn validate_column(column: usize, cells: usize) -> Result<(), OperationError> {
    if column >= cells {
        return Err(validation_failed(format!(
            "column {column} is out of range 0..={}",
            cells - 1
        )));
    }
    Ok(())
}

/// Write one bass cell (`value` `None` is a hold).
pub(crate) fn set_bass_cell(
    app: &mut App,
    id: u32,
    final_row: bool,
    column: usize,
    value: Option<u8>,
) -> Result<OperationOutput, OperationError> {
    validate_column(column, PATTERN_CELLS)?;
    if let Some(value) = value
        && value > BASS_DEGREE_MAX
    {
        return Err(validation_failed(format!(
            "value must be in 0..={BASS_DEGREE_MAX} or null"
        )));
    }
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Bass, id)?;
    let item = &song.libraries.bass[index];
    let current = if final_row {
        item.final_row[column]
    } else {
        item.basic[column]
    };
    let name = item.name.clone();
    if current == value {
        return Ok(OperationOutput::BassCellSet {
            id,
            name,
            final_row,
            column,
            value,
            changed: false,
        });
    }
    app.push_undo();
    let item = &mut open_song_mut(app)?.libraries.bass[index];
    if final_row {
        item.final_row[column] = value;
    } else {
        item.basic[column] = value;
    }
    app.mark_edited();
    Ok(OperationOutput::BassCellSet {
        id,
        name,
        final_row,
        column,
        value,
        changed: true,
    })
}

/// Copy a bass pattern's basic row over its final row.
pub(crate) fn copy_bass_basic_to_final(
    app: &mut App,
    id: u32,
) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Bass, id)?;
    let item = song.libraries.bass[index].clone();
    if item.basic == item.final_row {
        return Ok(OperationOutput::BassBasicCopied {
            id,
            name: item.name,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.libraries.bass[index].final_row = item.basic;
    app.mark_edited();
    Ok(OperationOutput::BassBasicCopied {
        id,
        name: item.name,
        changed: true,
    })
}

fn validate_drum_value(app: &App, value: Option<u8>) -> Result<(), OperationError> {
    if let Some(value) = value {
        if !(INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).contains(&value) {
            return Err(validation_failed(format!(
                "value must be in {INSTRUMENT_KEY_MIN}..={INSTRUMENT_KEY_MAX} or null"
            )));
        }
        if app.library().instrument_by_key(value).is_none() {
            return Err(validation_failed(format!(
                "key {value:X} has no instrument"
            )));
        }
    }
    Ok(())
}

/// Write one drum cell (`value` `None` is a hold).
pub(crate) fn set_drum_cell(
    app: &mut App,
    id: u32,
    final_row: bool,
    column: usize,
    value: Option<u8>,
) -> Result<OperationOutput, OperationError> {
    validate_column(column, DRUM_CELLS)?;
    validate_drum_value(app, value)?;
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Drums, id)?;
    let item = &song.libraries.drums[index];
    let current = if final_row {
        item.final_row[column]
    } else {
        item.basic[column]
    };
    let name = item.name.clone();
    if current == value {
        return Ok(OperationOutput::DrumCellSet {
            id,
            name,
            final_row,
            column,
            value,
            changed: false,
        });
    }
    app.push_undo();
    let item = &mut open_song_mut(app)?.libraries.drums[index];
    if final_row {
        item.final_row[column] = value;
    } else {
        item.basic[column] = value;
    }
    app.mark_edited();
    Ok(OperationOutput::DrumCellSet {
        id,
        name,
        final_row,
        column,
        value,
        changed: true,
    })
}

/// Replace both drum rows of one drum pattern.
pub(crate) fn set_drum_rows(
    app: &mut App,
    id: u32,
    basic: DrumRow,
    final_row: DrumRow,
) -> Result<OperationOutput, OperationError> {
    for value in basic.iter().chain(final_row.iter()).flatten() {
        validate_drum_value(app, Some(*value))?;
    }
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Drums, id)?;
    let item = song.libraries.drums[index].clone();
    let changed = item.basic != basic || item.final_row != final_row;
    if !changed {
        return Ok(OperationOutput::DrumRowsSet {
            id,
            name: item.name,
            basic: item.basic,
            final_row: item.final_row,
            changed: false,
        });
    }
    app.push_undo();
    let target = &mut open_song_mut(app)?.libraries.drums[index];
    target.basic = basic;
    target.final_row = final_row;
    app.mark_edited();
    Ok(OperationOutput::DrumRowsSet {
        id,
        name: item.name,
        basic,
        final_row,
        changed: true,
    })
}

/// Write one rhythm cell.
pub(crate) fn set_rhythm_cell(
    app: &mut App,
    id: u32,
    column: usize,
    cell: RhythmCell,
) -> Result<OperationOutput, OperationError> {
    validate_column(column, RHYTHM_STEPS)?;
    let song = open_song(app)?;
    let index = item_index(&song.libraries, LibraryKind::Rhythms, id)?;
    let item = &song.libraries.rhythms[index];
    let name = item.name.clone();
    if item.steps[column] == cell {
        return Ok(OperationOutput::RhythmCellSet {
            id,
            name,
            column,
            cell,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.libraries.rhythms[index].steps[column] = cell;
    app.mark_edited();
    Ok(OperationOutput::RhythmCellSet {
        id,
        name,
        column,
        cell,
        changed: true,
    })
}
