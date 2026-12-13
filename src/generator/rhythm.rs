//! `get_rhythm_set` / `has_16th_note`: per-bar rhythm draws with the source's redraw rules.

use rand::RngExt;

use crate::model::rhythm::{Rhythm, RhythmCell};

use super::GeneratorError;
use super::engine::Engine;

/// Both loops are capped; the source's `while True` would otherwise hang.
const MAX_DRAWS: usize = 1_000;

/// The source's fixed sub-lane rhythm: an onset on every even step, holds elsewhere.
fn sub_rhythm() -> [RhythmCell; 16] {
    let mut line = [RhythmCell::Hold; 16];
    for (index, cell) in line.iter_mut().enumerate() {
        if index % 2 == 0 {
            *cell = RhythmCell::Onset;
        }
    }
    line
}

/// `has_16th_note` means two consecutive `0` (onset) cells.
pub(crate) fn has_16th_note(line: &[RhythmCell; 16]) -> bool {
    let mut previous_onset = false;
    for cell in line {
        let onset = *cell == RhythmCell::Onset;
        if onset && previous_onset {
            return true;
        }
        previous_onset = onset;
    }
    false
}

/// One rhythm set: `(loc, value)` where `value` is `0` (onset) or `-1` (rest), followed by
/// two `(total_len, -1)` sentinels. Entries accumulate across `use16` redraws exactly as
/// the source's `results` list does.
pub(crate) fn get_rhythm_set(
    engine: &mut Engine,
    is_sub: bool,
    use16: bool,
) -> Result<Vec<(usize, i32)>, GeneratorError> {
    // Source resets its chord walk state on every rhythm-set draw.
    engine.cur_chord_idx = -1;
    engine.cur_chord_loc = -1;
    engine.is_repeat = false;
    engine.chord_list = 0;
    engine.prev_note = -1;
    engine.first_in_chord = true;

    let rhythms = &engine.library.rhythms;
    let bars = engine.bars();
    let mut results: Vec<(usize, i32)> = Vec::new();
    let mut used16 = false;
    let mut redraws = 0usize;

    loop {
        for bar in 0..bars {
            if is_sub {
                push_line(&mut results, bar, &sub_rhythm());
                continue;
            }
            let line = draw_bar_line(engine, rhythms, use16, &mut used16)?;
            push_line(&mut results, bar, &line);
        }
        redraws += 1;
        if is_sub || !use16 || used16 || redraws >= MAX_DRAWS {
            break;
        }
    }
    if redraws >= MAX_DRAWS && !is_sub && use16 && !used16 {
        return Err(GeneratorError::NoValidRhythm);
    }

    let total_len = engine.total_len;
    results.push((total_len, -1));
    results.push((total_len, -1));
    Ok(results)
}

fn draw_bar_line(
    engine: &mut Engine,
    rhythms: &[Rhythm],
    use16: bool,
    used16: &mut bool,
) -> Result<[RhythmCell; 16], GeneratorError> {
    let mut draws = 0usize;
    loop {
        draws += 1;
        if draws > MAX_DRAWS || rhythms.is_empty() {
            return Err(GeneratorError::NoValidRhythm);
        }
        let index = engine.rng.random_range(0..rhythms.len());
        let line = rhythms[index].steps;
        if has_16th_note(&line) {
            if !use16 {
                continue;
            }
            // Set as soon as such a pattern is drawn, before the null-first retry.
            *used16 = true;
        }
        // Avoid patterns that start with a sustained note.
        if line[0] != RhythmCell::Hold {
            return Ok(line);
        }
    }
}

fn push_line(results: &mut Vec<(usize, i32)>, bar: usize, line: &[RhythmCell; 16]) {
    for (index, cell) in line.iter().enumerate() {
        let value = match cell {
            RhythmCell::Onset => 0,
            RhythmCell::Rest => -1,
            RhythmCell::Hold => continue,
        };
        results.push((bar * 16 + index, value));
    }
}
