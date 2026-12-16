//! Params-popup edits: adjust a control row, a lane control, or clear it.
//!
//! The popup computes each new value from the resolved cursor baseline
//! (its session state), then writes through the operation layer's session
//! applies — the handler's `ensure_push` keeps the one-snapshot-per-session
//! rule, and the applies own the field writes and dirty marking.

use crate::model::layout::Layout;
use crate::model::note::STEP_DENOMINATORS;
use crate::model::step::Meter;

use super::super::super::app::App;
use super::super::{refresh_lanes, resolve};
use crate::model::ids::{PatternId, ToneId};
use crate::model::step::Lane;
use crate::ui::operations::{OverrideField, timing_ops};

/// Write step timing through the session apply, surfacing a refusal as the
/// status message instead of swallowing it. (The popup's own guards run
/// first — bar-start meter, clamped ranges — so refusals here mean a bug or
/// a stale cursor, and the status line is where they belong.)
fn apply_timing(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    speed: OverrideField<u16>,
    meter: OverrideField<crate::model::step::Meter>,
    step_denominator: OverrideField<u8>,
) {
    if let Err(error) =
        timing_ops::set_step_timing_session(app, pattern_id, step, speed, meter, step_denominator)
    {
        app.set_status(error.message());
    }
}

/// Write a pattern layout override through the session apply (see
/// [`apply_timing`]).
fn apply_layout(
    app: &mut App,
    pattern_id: PatternId,
    layout: Option<crate::model::layout::Layout>,
) {
    if let Err(error) =
        crate::ui::operations::context_ops::set_pattern_layout_session(app, pattern_id, layout)
    {
        app.set_status(error.message());
    }
}

/// Write lane controls through the session apply (see [`apply_timing`]).
fn apply_controls(
    app: &mut App,
    pattern_id: PatternId,
    step: usize,
    lane: Lane,
    tone: OverrideField<ToneId>,
    volume: OverrideField<u8>,
    gate: OverrideField<u8>,
) {
    if let Err(error) =
        timing_ops::set_lane_controls_session(app, pattern_id, step, lane, tone, volume, gate)
    {
        app.set_status(error.message());
    }
}

pub(super) fn adjust(app: &mut App, delta: i32) {
    let Some((column, row)) = app.tracker.as_ref().map(|tracker| {
        (
            tracker.column,
            tracker.params.map_or(0, |params| params.row),
        )
    }) else {
        return;
    };
    if column == 0 {
        control_adjust(app, row, delta);
    } else {
        lane_adjust(app, row, delta);
    }
}

fn control_adjust(app: &mut App, row: usize, delta: i32) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let step = tracker.cursor_step;
    let pattern_id = tracker.pattern_id;
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(pattern_id) else {
        return;
    };
    let resolved = resolve::resolve(song, pattern, tracker.anchor, step);
    match row {
        0 => {
            let next = (i32::from(resolved.speed) - delta * 8).clamp(120, 432) as u16;
            super::ensure_push(app);
            apply_timing(
                app,
                pattern_id,
                step,
                OverrideField::Set(next),
                OverrideField::Unchanged,
                OverrideField::Unchanged,
            );
        }
        1 => {
            if step != 0 {
                app.set_status("Beat can only change on a bar start");
                return;
            }
            let index = Meter::ALL
                .iter()
                .position(|meter| *meter == resolved.meter)
                .unwrap_or(0);
            let next = (index as i32 + delta).rem_euclid(Meter::ALL.len() as i32) as usize;
            super::ensure_push(app);
            apply_timing(
                app,
                pattern_id,
                step,
                OverrideField::Unchanged,
                OverrideField::Set(Meter::ALL[next]),
                OverrideField::Unchanged,
            );
        }
        2 => {
            let index = STEP_DENOMINATORS
                .iter()
                .position(|value| *value == resolved.step)
                .unwrap_or(4);
            let next = (index as i32 + delta).rem_euclid(STEP_DENOMINATORS.len() as i32) as usize;
            super::ensure_push(app);
            apply_timing(
                app,
                pattern_id,
                step,
                OverrideField::Unchanged,
                OverrideField::Unchanged,
                OverrideField::Set(STEP_DENOMINATORS[next]),
            );
        }
        _ => {
            let layout = pattern.layout.unwrap_or(song.generator.layout);
            let index = Layout::ALL
                .iter()
                .position(|candidate| *candidate == layout)
                .unwrap_or(0);
            let next = (index as i32 + delta).rem_euclid(Layout::ALL.len() as i32) as usize;
            super::ensure_push(app);
            apply_layout(app, pattern_id, Some(Layout::ALL[next]));
            refresh_lanes(app);
        }
    }
}

fn lane_adjust(app: &mut App, row: usize, delta: i32) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let Some(lane) = tracker.cursor_lane() else {
        return;
    };
    let step = tracker.cursor_step;
    let pattern_id = tracker.pattern_id;
    let anchor = tracker.anchor;
    let Some(song) = app.song.as_ref() else {
        return;
    };
    let Some(pattern) = song.pattern(pattern_id) else {
        return;
    };
    let resolved = resolve::resolve(song, pattern, anchor, step);
    let Some(state) = resolved
        .lanes
        .iter()
        .find(|(candidate, _)| *candidate == lane)
        .map(|(_, state)| *state)
    else {
        return;
    };
    let tone = match row {
        0 => {
            let library = &song.libraries;
            if library.tones.is_empty() {
                return;
            }
            let index = library
                .tones
                .iter()
                .position(|tone| tone.id == state.tone)
                .unwrap_or(0);
            let next = (index as i32 + delta).rem_euclid(library.tones.len() as i32) as usize;
            Some(library.tones[next].id)
        }
        _ => None,
    };
    super::ensure_push(app);
    match row {
        0 => {
            if let Some(tone) = tone {
                apply_controls(
                    app,
                    pattern_id,
                    step,
                    lane,
                    OverrideField::Set(tone),
                    OverrideField::Unchanged,
                    OverrideField::Unchanged,
                );
                app.tracker_lane_tone = Some(tone);
            }
        }
        1 => {
            let next = (i32::from(state.volume) + delta).clamp(1, 7) as u8;
            apply_controls(
                app,
                pattern_id,
                step,
                lane,
                OverrideField::Unchanged,
                OverrideField::Set(next),
                OverrideField::Unchanged,
            );
        }
        _ => {
            let next = (i32::from(state.gate) + delta).clamp(1, 16) as u8;
            apply_controls(
                app,
                pattern_id,
                step,
                lane,
                OverrideField::Unchanged,
                OverrideField::Unchanged,
                OverrideField::Set(next),
            );
        }
    }
}

pub(super) fn clear_field(app: &mut App) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    let column = tracker.column;
    let row = tracker.params.map_or(0, |params| params.row);
    let step = tracker.cursor_step;
    let pattern_id = tracker.pattern_id;
    let lane = tracker.cursor_lane();
    if column == 0 {
        if row == 3 {
            super::ensure_push(app);
            apply_layout(app, pattern_id, None);
            refresh_lanes(app);
            return;
        }
        super::ensure_push(app);
        let (speed, meter, denominator) = match row {
            0 => (
                OverrideField::Clear,
                OverrideField::Unchanged,
                OverrideField::Unchanged,
            ),
            1 => (
                OverrideField::Unchanged,
                OverrideField::Clear,
                OverrideField::Unchanged,
            ),
            _ => (
                OverrideField::Unchanged,
                OverrideField::Unchanged,
                OverrideField::Clear,
            ),
        };
        let _ =
            timing_ops::set_step_timing_session(app, pattern_id, step, speed, meter, denominator);
        return;
    }
    let Some(lane) = lane else {
        return;
    };
    super::ensure_push(app);
    let (tone, volume, gate) = match row {
        0 => (
            OverrideField::Clear,
            OverrideField::Unchanged,
            OverrideField::Unchanged,
        ),
        1 => (
            OverrideField::Unchanged,
            OverrideField::Clear,
            OverrideField::Unchanged,
        ),
        _ => (
            OverrideField::Unchanged,
            OverrideField::Unchanged,
            OverrideField::Clear,
        ),
    };
    apply_controls(app, pattern_id, step, lane, tone, volume, gate);
}

pub(super) fn accumulate(app: &mut App, digit: u32) {
    let Some(tracker) = app.tracker.as_ref() else {
        return;
    };
    if tracker.column == 0 {
        return;
    }
    let Some(lane) = tracker.cursor_lane() else {
        return;
    };
    let row = tracker.params.map_or(0, |params| params.row);
    let stock = tracker.params.map_or(0, |params| params.numstock);
    let step = tracker.cursor_step;
    let pattern_id = tracker.pattern_id;
    let next_stock = stock.saturating_mul(10).saturating_add(digit);
    if let Some(params) = app
        .tracker
        .as_mut()
        .and_then(|tracker| tracker.params.as_mut())
    {
        params.numstock = next_stock;
    }
    super::ensure_push(app);
    match row {
        0 => {
            let tone = app
                .song
                .as_ref()
                .and_then(|song| {
                    song.libraries
                        .tones
                        .iter()
                        .find(|tone| tone.id == next_stock)
                })
                .map(|tone| tone.id);
            if let Some(tone) = tone {
                apply_controls(
                    app,
                    pattern_id,
                    step,
                    lane,
                    OverrideField::Set(tone),
                    OverrideField::Unchanged,
                    OverrideField::Unchanged,
                );
                app.tracker_lane_tone = Some(tone);
            } else {
                app.set_status("no such tone");
            }
        }
        1 => {
            apply_controls(
                app,
                pattern_id,
                step,
                lane,
                OverrideField::Unchanged,
                OverrideField::Set(next_stock.min(7) as u8),
                OverrideField::Unchanged,
            );
        }
        _ => {
            apply_controls(
                app,
                pattern_id,
                step,
                lane,
                OverrideField::Unchanged,
                OverrideField::Unchanged,
                OverrideField::Set(next_stock.min(16) as u8),
            );
        }
    }
}
