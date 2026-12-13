//! Tracker lane-cell edits: write a lane object, clear one, or clear a step's timing.

use crate::model::step::LaneStep;

use super::super::super::app::App;
use super::super::range;

/// Replace one lane cell through `edit`, snapshotting only when it changes.
pub(super) fn write_lane(
    app: &mut App,
    lane: crate::model::step::Lane,
    step: usize,
    edit: impl FnOnce(&mut LaneStep),
) -> bool {
    let pattern_id = app.tracker.as_ref().map(|tracker| tracker.pattern_id);
    let Some(pattern_id) = pattern_id else {
        return false;
    };
    let Some(cell) = app
        .song
        .as_ref()
        .and_then(|song| song.pattern(pattern_id))
        .and_then(|pattern| pattern.steps.get(step))
        .map(|row| row.lane(lane))
    else {
        return false;
    };
    let mut updated = *cell;
    edit(&mut updated);
    if updated == *cell {
        return false;
    }
    app.push_undo();
    if let Some(row) = app
        .song
        .as_mut()
        .and_then(|song| {
            song.patterns
                .iter_mut()
                .find(|pattern| pattern.id == pattern_id)
        })
        .and_then(|pattern| pattern.steps.get_mut(step))
    {
        *row.lane_mut(lane) = updated;
    }
    app.mark_edited();
    app.tracker_lane_tone = super::super::current_lane_tone(app);
    true
}

pub(super) fn backspace(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if tracker.range_anchor.is_some() {
        range::delete_block(app);
        return;
    }
    let step = tracker.cursor_step;
    if step >= crate::model::song::PATTERN_STEPS {
        super::advance(app, -1);
        return;
    }
    if tracker.column == 0 {
        if step == 0 {
            return;
        }
        if clear_timing(app, step) {
            super::advance(app, -1);
        }
        return;
    }
    let Some(lane) = tracker.cursor_lane() else {
        return;
    };
    if write_lane(app, lane, step, |cell| *cell = LaneStep::hold()) {
        super::advance(app, -1);
    }
}

fn clear_timing(app: &mut App, step: usize) -> bool {
    let Some(pattern_id) = app.tracker.as_ref().map(|tracker| tracker.pattern_id) else {
        return false;
    };
    let Some(row) = app
        .song
        .as_ref()
        .and_then(|song| song.pattern(pattern_id))
        .and_then(|pattern| pattern.steps.get(step))
    else {
        return false;
    };
    if row.speed.is_none() && row.meter.is_none() && row.step.is_none() {
        return false;
    }
    app.push_undo();
    if let Some(row) = app
        .song
        .as_mut()
        .and_then(|song| {
            song.patterns
                .iter_mut()
                .find(|pattern| pattern.id == pattern_id)
        })
        .and_then(|pattern| pattern.steps.get_mut(step))
    {
        row.speed = None;
        row.meter = None;
        row.step = None;
    }
    app.mark_edited();
    true
}
