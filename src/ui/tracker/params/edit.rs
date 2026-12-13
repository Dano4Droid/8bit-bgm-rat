//! Params-popup edits: adjust a control row, a lane control, or clear it.

use crate::model::layout::Layout;
use crate::model::note::STEP_DENOMINATORS;
use crate::model::step::Meter;

use super::super::super::app::App;
use super::super::{refresh_lanes, resolve};

const METERS: [Meter; 9] = [
    Meter { num: 1, den: 8 },
    Meter { num: 1, den: 4 },
    Meter { num: 3, den: 8 },
    Meter { num: 2, den: 4 },
    Meter { num: 5, den: 8 },
    Meter { num: 3, den: 4 },
    Meter { num: 7, den: 8 },
    Meter { num: 4, den: 4 },
    Meter { num: 5, den: 4 },
];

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
            super::set_step(app, pattern_id, step, |row| row.speed = Some(next));
        }
        1 => {
            if step != 0 {
                app.set_status("Beat can only change on a bar start");
                return;
            }
            let index = METERS
                .iter()
                .position(|meter| *meter == resolved.meter)
                .unwrap_or(0);
            let next = (index as i32 + delta).rem_euclid(METERS.len() as i32) as usize;
            super::ensure_push(app);
            super::set_step(app, pattern_id, step, |row| row.meter = Some(METERS[next]));
        }
        2 => {
            let index = STEP_DENOMINATORS
                .iter()
                .position(|value| *value == resolved.step)
                .unwrap_or(4);
            let next = (index as i32 + delta).rem_euclid(STEP_DENOMINATORS.len() as i32) as usize;
            super::ensure_push(app);
            super::set_step(app, pattern_id, step, |row| {
                row.step = Some(STEP_DENOMINATORS[next])
            });
        }
        _ => {
            let layout = pattern.layout.unwrap_or(song.generator.layout);
            let index = Layout::ALL
                .iter()
                .position(|candidate| *candidate == layout)
                .unwrap_or(0);
            let next = (index as i32 + delta).rem_euclid(Layout::ALL.len() as i32) as usize;
            super::ensure_push(app);
            if let Some(pattern) = pattern_mut(app, pattern_id) {
                pattern.layout = Some(Layout::ALL[next]);
            }
            app.mark_edited();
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
                super::set_lane(app, pattern_id, step, lane, |cell| cell.tone = Some(tone));
                app.tracker_lane_tone = Some(tone);
            }
        }
        1 => {
            let next = (i32::from(state.volume) + delta).clamp(1, 7) as u8;
            super::set_lane(app, pattern_id, step, lane, |cell| cell.volume = Some(next));
        }
        _ => {
            let next = (i32::from(state.gate) + delta).clamp(1, 16) as u8;
            super::set_lane(app, pattern_id, step, lane, |cell| cell.gate = Some(next));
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
            if let Some(pattern) = pattern_mut(app, pattern_id) {
                pattern.layout = None;
            }
            app.mark_edited();
            refresh_lanes(app);
            return;
        }
        if step == 0 {
            return;
        }
        super::ensure_push(app);
        if let Some(cell) = step_mut(app, pattern_id, step) {
            match row {
                0 => cell.speed = None,
                1 => cell.meter = None,
                _ => cell.step = None,
            }
        }
        app.mark_edited();
        return;
    }
    let Some(lane) = lane else {
        return;
    };
    super::ensure_push(app);
    if let Some(cell) = step_mut(app, pattern_id, step) {
        let cell = cell.lane_mut(lane);
        match row {
            0 => cell.tone = None,
            1 => cell.volume = None,
            _ => cell.gate = None,
        }
    }
    app.mark_edited();
}

fn pattern_mut(
    app: &mut App,
    pattern_id: crate::model::ids::PatternId,
) -> Option<&mut crate::model::song::Pattern> {
    app.song
        .as_mut()?
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == pattern_id)
}

fn step_mut(
    app: &mut App,
    pattern_id: crate::model::ids::PatternId,
    step: usize,
) -> Option<&mut crate::model::step::Step> {
    pattern_mut(app, pattern_id)?.steps.get_mut(step)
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
                super::set_lane(app, pattern_id, step, lane, |cell| cell.tone = Some(tone));
                app.tracker_lane_tone = Some(tone);
            } else {
                app.set_status("no such tone");
            }
        }
        1 => super::set_lane(app, pattern_id, step, lane, |cell| {
            cell.volume = Some(next_stock.min(7) as u8)
        }),
        _ => super::set_lane(app, pattern_id, step, lane, |cell| {
            cell.gate = Some(next_stock.min(16) as u8)
        }),
    }
}
