//! Tracker range operations: block selection, copy, paste, delete and transpose.

use crate::model::note::LaneNote;
use crate::model::song::PATTERN_STEPS;
use crate::model::step::{Lane, LaneStep, Meter};

use super::super::app::App;
use super::TrackerState;

/// One copied lane cell.
#[derive(Debug, Clone)]
struct ClipLane {
    cell: LaneStep,
}

/// One copied row: timing overrides plus every lane in the copied column range.
#[derive(Debug, Clone)]
struct ClipRow {
    speed: Option<u16>,
    meter: Option<Meter>,
    step: Option<u8>,
    lanes: Vec<ClipLane>,
}

/// A copied block; the destination starts at the cursor.
#[derive(Debug, Clone)]
pub struct Clipboard {
    /// The leftmost copied display column: `0` is the control block.
    start_column: usize,
    /// The rightmost copied display column.
    end_column: usize,
    rows: Vec<ClipRow>,
}

/// The inclusive block the cursor and range anchor describe.
pub(crate) fn block(tracker: &TrackerState) -> (usize, usize, usize, usize) {
    let (column, step) = (tracker.column, tracker.cursor_step);
    let Some((anchor_column, anchor_step)) = tracker.range_anchor else {
        return (column, column, step, step);
    };
    let steps = (
        anchor_step.min(tracker.cursor_step).min(PATTERN_STEPS - 1),
        anchor_step.max(tracker.cursor_step).min(PATTERN_STEPS - 1),
    );
    if anchor_column == 0 || column == 0 {
        return (0, 4, steps.0, steps.1);
    }
    (
        column.min(anchor_column),
        column.max(anchor_column),
        steps.0,
        steps.1,
    )
}

/// Delete the selected block; step 0's BPM/Beat/Tick are preserved.
pub(crate) fn delete_block(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let (col1, col2, step1, step2) = block(tracker);
    let lanes = tracker.lanes.clone();
    let pattern_id = tracker.pattern_id;
    app.push_undo();
    if let Some(pattern) = app.song.as_mut().and_then(|song| {
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == pattern_id)
    }) {
        for step in step1..=step2 {
            let Some(row) = pattern.steps.get_mut(step) else {
                continue;
            };
            if col1 == 0 && step != 0 {
                row.speed = None;
                row.meter = None;
                row.step = None;
            }
            for column in col1.max(1)..=col2 {
                if let Some(lane) = lanes.get(column - 1) {
                    *row.lane_mut(*lane) = LaneStep::hold();
                }
            }
        }
    }
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.range_anchor = None;
    }
    app.mark_edited();
}

/// Copy the cursor block to the shared clipboard. Copy pushes no undo snapshot.
pub(crate) fn copy(app: &mut App) {
    if app.is_playing() {
        return;
    }
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(tracker.pattern_id) else {
        return;
    };
    let (col1, col2, step1, step2) = block(tracker);
    let mut rows = Vec::new();
    for step in step1..=step2 {
        let Some(row) = pattern.steps.get(step) else {
            continue;
        };
        let mut lanes = Vec::new();
        for column in col1.max(1)..=col2 {
            if let Some(lane) = tracker.lanes.get(column - 1) {
                lanes.push(ClipLane {
                    cell: *row.lane(*lane),
                });
            }
        }
        rows.push(ClipRow {
            speed: if col1 == 0 { row.speed } else { None },
            meter: if col1 == 0 { row.meter } else { None },
            step: if col1 == 0 { row.step } else { None },
            lanes,
        });
    }
    app.tracker_clipboard = Some(Clipboard {
        start_column: col1,
        end_column: col2,
        rows,
    });
    if let Some(tracker) = app.tracker.as_mut() {
        tracker.range_anchor = None;
    }
    app.set_status("Copied");
}

/// Paste the clipboard at the cursor, refusing into the control block unless it was copied
/// from a block that included the control columns.
pub(crate) fn paste(app: &mut App) {
    if app.is_playing() {
        return;
    }
    let Some(clipboard) = app.tracker_clipboard.clone() else {
        app.set_status("No copied data");
        return;
    };
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let base_column = tracker.column;
    let base_step = tracker.cursor_step;
    let pattern_id = tracker.pattern_id;
    if base_column == 0 && clipboard.start_column != 0 {
        app.set_status("Cannot paste");
        return;
    }
    let available = 4usize.saturating_sub(base_column.saturating_sub(1));
    let lane_count = if base_column == 0 {
        4
    } else {
        clipboard.end_column.saturating_sub(clipboard.start_column) + 1
    };
    if base_column > 0 && lane_count > available {
        app.set_status("Cannot paste");
        return;
    }
    if base_step + clipboard.rows.len() > PATTERN_STEPS {
        app.set_status("Cannot paste");
        return;
    }
    let destination: Vec<Lane> = if base_column == 0 {
        tracker.lanes.clone()
    } else {
        tracker
            .lanes
            .iter()
            .skip(base_column - 1)
            .take(lane_count)
            .copied()
            .collect()
    };
    app.push_undo();
    if let Some(pattern) = app.song.as_mut().and_then(|song| {
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == pattern_id)
    }) {
        for (offset, clip) in clipboard.rows.iter().enumerate() {
            let step = base_step + offset;
            let Some(row) = pattern.steps.get_mut(step) else {
                continue;
            };
            if clipboard.start_column == 0 && base_column == 0 {
                if step != 0 || clip.speed.is_some() {
                    row.speed = clip.speed;
                }
                if step != 0 || clip.meter.is_some() {
                    row.meter = clip.meter;
                }
                if step != 0 || clip.step.is_some() {
                    row.step = clip.step;
                }
            }
            for (index, clipped) in clip.lanes.iter().enumerate() {
                if let Some(lane) = destination.get(index) {
                    *row.lane_mut(*lane) = clipped.cell;
                }
            }
        }
    }
    app.mark_edited();
    app.set_status("Pasted");
    if let Some(tracker) = app.tracker.as_mut() {
        let moved = tracker.cursor_step + clipboard.rows.len();
        tracker.cursor_step = moved.min(PATTERN_STEPS);
    }
}

/// Transpose the block by `delta`; refused when any pitch would leave `0..=59`.
/// Transpose pushes no undo snapshot, matching the source.
pub(crate) fn transpose(app: &mut App, delta: i32) {
    if app.is_playing() {
        return;
    }
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(tracker.pattern_id) else {
        return;
    };
    let (col1, col2, step1, step2) = block(tracker);
    let mut updates: Vec<(usize, Lane, LaneNote)> = Vec::new();
    for step in step1..=step2 {
        let Some(row) = pattern.steps.get(step) else {
            continue;
        };
        for column in col1.max(1)..=col2 {
            let Some(lane) = tracker.lanes.get(column - 1) else {
                continue;
            };
            if let LaneNote::Pitch(pitch) = row.lane(*lane).note {
                let target = (i32::from(pitch) + delta).clamp(0, 59) as u8;
                if target != pitch {
                    updates.push((step, *lane, LaneNote::Pitch(target)));
                }
            }
        }
    }
    let pattern_id = tracker.pattern_id;
    let mut changed = false;
    if let Some(pattern) = app.song.as_mut().and_then(|song| {
        song.patterns
            .iter_mut()
            .find(|pattern| pattern.id == pattern_id)
    }) {
        for (step, lane, note) in updates {
            if let Some(row) = pattern.steps.get_mut(step) {
                row.lane_mut(lane).note = note;
                changed = true;
            }
        }
    }
    if changed {
        app.mark_edited();
        app.markers.clear();
    }
}
