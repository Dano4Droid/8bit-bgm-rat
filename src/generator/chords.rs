//! `set_chord_lists` / `make_chord_notes`: the per-span candidate lists the melody and
//! sub lanes draw from, rebuilt on each melody retry.

use crate::model::chord::{ChordMask, Role};
use crate::model::layout::Layout;
use crate::model::song::GeneratorParams;

use super::spans::SpanSpec;
use super::{GeneratorError, SUBMELODY_DIFF};

/// One entry of the generated chord list (the source's `chord_list` dict).
#[derive(Debug, Clone)]
pub(crate) struct ChordList {
    pub loc: usize,
    /// Effective root used by the bass search.
    pub base: u8,
    /// The progression entry's explicit base, carried into stored chord spans.
    pub base_override: Option<u8>,
    pub no_root: bool,
    /// `(note, mask digit)` candidates, low to high, inside the source's 16-semitone window.
    pub notes: Vec<(u16, u8)>,
    /// The 12 mask digits exactly as the source's `notes_origin`.
    pub notes_origin: [u8; 12],
    /// Flat spec index of the repeated entry; empty `notes` for a repeat.
    pub repeat: Option<usize>,
}

/// The source's mask digit for a role.
pub(crate) fn role_digit(role: Role) -> u8 {
    match role {
        Role::Unused => 0,
        Role::Required => 1,
        Role::Root => 2,
        Role::Tone => 3,
        Role::Extension => 9,
    }
}

/// The mask's 12 digits in source order.
pub(crate) fn mask_digits(mask: ChordMask) -> [u8; 12] {
    let mut digits = [0u8; 12];
    for (slot, role) in digits.iter_mut().zip(mask.roles()) {
        *slot = role_digit(role);
    }
    digits
}

/// Rebuild a mask from its digits.
pub(crate) fn mask_from_digits(digits: &[u8; 12]) -> ChordMask {
    let text: String = digits
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    ChordMask::parse(&text).expect("role digits always form a legal mask")
}

/// Build the candidate note list for one mask.
///
/// Walks semitones upward from `12 + transpose`, emits `1`/`2`/`3`/`9` cells once the
/// note reaches `melo_lowest_note + SUBMELODY_DIFF`, and stops after the first emitted
/// note + 15 semitones (inclusive). A legal mask always has an eligible cell, but the
/// walk also stops after one full octave past the threshold so an illegal mask returns
/// an error instead of hanging.
pub(crate) fn make_chord_notes(
    digits: &[u8; 12],
    params: &GeneratorParams,
    layout: Layout,
) -> Result<Vec<(u16, u8)>, GeneratorError> {
    let tone_up = if layout.sub { SUBMELODY_DIFF } else { 0 };
    let lowest = i32::from(params.melo_lowest_note) + i32::from(tone_up);
    let transpose = i32::from(params.transpose);
    let mut results = Vec::new();
    let mut highest: Option<i32> = None;
    let mut idx: i32 = 0;
    loop {
        let note_type = digits[idx.rem_euclid(12) as usize];
        let note = 12 + idx + transpose;
        if note >= lowest && matches!(note_type, 1 | 2 | 3 | 9) {
            results.push((note as u16, note_type));
            if highest.is_none() {
                highest = Some(note + 15);
            }
        }
        if let Some(highest) = highest {
            if note >= highest {
                break;
            }
        } else if note > lowest + 11 {
            // Defensive: one full octave after the threshold held no eligible cell.
            break;
        }
        idx += 1;
    }
    if results.is_empty() {
        return Err(GeneratorError::NoChordNotes {
            chord: mask_from_digits(digits).as_string(),
        });
    }
    Ok(results)
}

/// Build the full chord list from resolved span specs.
pub(crate) fn make_chord_lists(
    specs: &[SpanSpec],
    params: &GeneratorParams,
    layout: Layout,
) -> Result<Vec<ChordList>, GeneratorError> {
    specs
        .iter()
        .map(|spec| {
            // The source's `base` falls back to the mask's root cell (or 0).
            let base = spec.base.unwrap_or_else(|| spec.notes.derived_root());
            if spec.repeat.is_some() {
                // The source leaves a repeat's candidate list empty: it is served by the
                // bar-level repeat branch instead.
                return Ok(ChordList {
                    loc: spec.loc,
                    base,
                    base_override: spec.base,
                    no_root: false,
                    notes: Vec::new(),
                    notes_origin: [0; 12],
                    repeat: spec.repeat,
                });
            }
            let notes_origin = mask_digits(spec.notes);
            Ok(ChordList {
                loc: spec.loc,
                base,
                base_override: spec.base,
                no_root: spec.notes.no_root(),
                notes: make_chord_notes(&notes_origin, params, layout)?,
                notes_origin,
                repeat: None,
            })
        })
        .collect()
}
