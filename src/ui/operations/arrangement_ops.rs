//! Arrangement, play-range and song-tempo edits.
//!
//! The arrangement mutations port the Song page handlers literally —
//! including each handler's exact snapshot timing relative to the
//! play-range extension — so undo behaviour is unchanged. The play range
//! keeps its no-undo-snapshot carve-out and stops playback on a real change;
//! a no-op leaves the song clean. The BPM cycle keeps its snapshot, preset
//! clearing and playback stop.

use crate::model::ids::PatternId;
use crate::model::note::SONG_SPEEDS;

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{open_song, open_song_mut, pattern, pattern_name, validation_failed};
use super::types::OperationError;

fn slot_out_of_range(slot: usize, len: usize) -> OperationError {
    validation_failed(format!(
        "arrangement slot {slot} is out of range for {len} slot(s)"
    ))
}

/// Insert a reference to `pattern_id` at arrangement `slot` (which may equal
/// the arrangement length to append).
pub(crate) fn insert_arrangement_reference(
    app: &mut App,
    pattern_id: PatternId,
    slot: usize,
) -> Result<OperationOutput, OperationError> {
    let name = pattern_name(app, pattern_id)?;
    let old_len = open_song(app)?.arrangement.len();
    if slot > old_len {
        return Err(slot_out_of_range(slot, old_len));
    }
    app.extend_play_range_for_insert(slot, old_len);
    app.push_undo();
    let song = open_song_mut(app)?;
    song.arrangement.insert(slot, pattern_id);
    if song.arrangement.len() == 1 {
        song.playback.play_start = 0;
        song.playback.play_end = 0;
    }
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::ArrangementReferenceInserted {
        pattern_id,
        name,
        slot,
    })
}

/// Replace the reference at `slot`; an empty arrangement inserts at slot 0.
pub(crate) fn replace_arrangement_reference(
    app: &mut App,
    pattern_id: PatternId,
    slot: usize,
) -> Result<OperationOutput, OperationError> {
    let name = pattern_name(app, pattern_id)?;
    let len = open_song(app)?.arrangement.len();
    if len == 0 {
        if slot != 0 {
            return Err(slot_out_of_range(slot, 0));
        }
        insert_arrangement_reference(app, pattern_id, 0)?;
        return Ok(OperationOutput::ArrangementReferenceReplaced {
            pattern_id,
            name,
            slot: 0,
            previous_pattern_id: None,
            inserted: true,
            changed: true,
        });
    }
    let previous_pattern_id = open_song(app)?.arrangement[slot.min(len - 1)];
    if slot >= len {
        return Err(slot_out_of_range(slot, len));
    }
    if previous_pattern_id == pattern_id {
        return Ok(OperationOutput::ArrangementReferenceReplaced {
            pattern_id,
            name,
            slot,
            previous_pattern_id: Some(previous_pattern_id),
            inserted: false,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.arrangement[slot] = pattern_id;
    app.mark_edited();
    Ok(OperationOutput::ArrangementReferenceReplaced {
        pattern_id,
        name,
        slot,
        previous_pattern_id: Some(previous_pattern_id),
        inserted: false,
        changed: true,
    })
}

/// Duplicate the slot at `slot` as another reference inserted after it.
pub(crate) fn duplicate_arrangement_slot(
    app: &mut App,
    slot: usize,
) -> Result<OperationOutput, OperationError> {
    let (pattern_id, old_len) = {
        let song = open_song(app)?;
        let pattern_id = *song
            .arrangement
            .get(slot)
            .ok_or_else(|| slot_out_of_range(slot, song.arrangement.len()))?;
        (pattern_id, song.arrangement.len())
    };
    let name = pattern_name(app, pattern_id)?;
    app.extend_play_range_for_insert(slot + 1, old_len);
    app.push_undo();
    open_song_mut(app)?.arrangement.insert(slot + 1, pattern_id);
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::ArrangementSlotDuplicated {
        pattern_id,
        name,
        source_slot: slot,
        slot: slot + 1,
    })
}

/// Duplicate the slot at `slot` as a newly cloned pool pattern, referenced
/// directly after it.
pub(crate) fn duplicate_arrangement_slot_as_pattern(
    app: &mut App,
    slot: usize,
) -> Result<OperationOutput, OperationError> {
    let (source_pattern_id, old_len, source) = {
        let song = open_song(app)?;
        let pattern_id = *song
            .arrangement
            .get(slot)
            .ok_or_else(|| slot_out_of_range(slot, song.arrangement.len()))?;
        let source = pattern(song, pattern_id)?.clone();
        (pattern_id, song.arrangement.len(), source)
    };
    let new_id = open_song(app)?
        .patterns
        .iter()
        .map(|p| p.id)
        .max()
        .unwrap_or(0)
        + 1;
    app.push_undo();
    app.extend_play_range_for_insert(slot + 1, old_len);
    let song = open_song_mut(app)?;
    let mut copy = source;
    copy.id = new_id;
    copy.name = format!("{}*", copy.name);
    let name = copy.name.clone();
    song.patterns.push(copy);
    song.arrangement.insert(slot + 1, new_id);
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::ArrangementSlotDuplicatedAsPattern {
        pattern_id: new_id,
        name,
        source_pattern_id,
        source_slot: slot,
        slot: slot + 1,
    })
}

/// Remove the arrangement slot at `slot`.
pub(crate) fn remove_arrangement_slot(
    app: &mut App,
    slot: usize,
) -> Result<OperationOutput, OperationError> {
    let pattern_id = {
        let song = open_song(app)?;
        *song
            .arrangement
            .get(slot)
            .ok_or_else(|| slot_out_of_range(slot, song.arrangement.len()))?
    };
    let name = pattern(open_song(app)?, pattern_id)
        .map(|pattern| pattern.name.clone())
        .unwrap_or_default();
    app.push_undo();
    open_song_mut(app)?.arrangement.remove(slot);
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::ArrangementSlotRemoved {
        slot,
        pattern_id,
        name,
    })
}

/// Swap the arrangement slots at `slot` and `to` (the manual move swaps
/// rather than remove-inserting).
pub(crate) fn move_arrangement_slot(
    app: &mut App,
    slot: usize,
    to: usize,
) -> Result<OperationOutput, OperationError> {
    let (len, pattern_id) = {
        let song = open_song(app)?;
        let pattern_id = *song
            .arrangement
            .get(slot)
            .ok_or_else(|| slot_out_of_range(slot, song.arrangement.len()))?;
        (song.arrangement.len(), pattern_id)
    };
    if to >= len {
        return Err(slot_out_of_range(to, len));
    }
    let name = pattern_name(app, pattern_id)?;
    if slot == to {
        return Ok(OperationOutput::ArrangementSlotMoved {
            slot,
            to,
            pattern_id,
            name,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.arrangement.swap(slot, to);
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::ArrangementSlotMoved {
        slot,
        to,
        pattern_id,
        name,
        changed: true,
    })
}

/// Set either play-range handle, clamped exactly as the drag handles clamp
/// (start against the end, end against the (new) start).
///
/// No undo snapshot in either case. A changed range marks the song dirty,
/// clears the status line and export summary, and stops song playback; a
/// no-op answers `changed: false` and leaves all of that untouched.
pub(crate) fn set_play_range(
    app: &mut App,
    play_start: Option<usize>,
    play_end: Option<usize>,
) -> Result<OperationOutput, OperationError> {
    let (current_start, current_end, len) = {
        let song = open_song(app)?;
        (
            song.playback.play_start,
            song.playback.play_end,
            song.arrangement.len(),
        )
    };
    let Some(last) = len.checked_sub(1) else {
        return Ok(OperationOutput::PlayRangeUpdated {
            play_start: current_start,
            play_end: current_end,
            changed: false,
        });
    };
    let next_start = play_start.map_or(current_start, |slot| slot.min(last).min(current_end));
    let next_end = play_end.map_or(current_end, |slot| slot.min(last).max(next_start));
    let changed = next_start != current_start || next_end != current_end;
    if changed {
        let song = open_song_mut(app)?;
        song.playback.play_start = next_start;
        song.playback.play_end = next_end;
        app.mark_edited();
        app.stop_playback_if_song();
    }
    Ok(OperationOutput::PlayRangeUpdated {
        play_start: next_start,
        play_end: next_end,
        changed,
    })
}

/// Reset the play range to the whole arrangement. No undo snapshot in either
/// case; a changed range marks the song dirty, clears the status line and
/// export summary, and stops song playback, while an already-full range
/// answers `changed: false` and leaves all of that untouched.
pub(crate) fn reset_play_range(app: &mut App) -> Result<OperationOutput, OperationError> {
    let (play_start, play_end, changed) = {
        let song = open_song(app)?;
        let end = song.arrangement.len().saturating_sub(1);
        (
            0,
            end,
            song.playback.play_start != 0 || song.playback.play_end != end,
        )
    };
    if changed {
        let song = open_song_mut(app)?;
        song.playback.play_start = play_start;
        song.playback.play_end = play_end;
        app.mark_edited();
        app.stop_playback_if_song();
    }
    Ok(OperationOutput::PlayRangeUpdated {
        play_start,
        play_end,
        changed,
    })
}

/// Cycle the song-default tempo by `delta` allowed-speed steps, wrapping at
/// both ends. One snapshot, the stored preset cleared, dirty marked, and a
/// running song transport stopped — the manual `t`/`Shift+T` rule.
pub(crate) fn cycle_song_bpm(app: &mut App, delta: i32) -> Result<OperationOutput, OperationError> {
    if delta == 0 {
        return Err(validation_failed("bpm cycle delta must not be zero"));
    }
    let previous_speed = open_song(app)?.generator.speed;
    let next_speed = crate::ui::format::cycle_value(previous_speed, &SONG_SPEEDS, delta);
    app.push_undo();
    let song = open_song_mut(app)?;
    song.generator.speed = next_speed;
    song.generator.preset = None;
    app.mark_edited();
    app.stop_playback_if_song();
    Ok(OperationOutput::SongBpmCycled {
        previous_speed,
        speed: next_speed,
        bpm: crate::ui::tracker::bpm(next_speed),
        previous_bpm: crate::ui::tracker::bpm(previous_speed),
    })
}
