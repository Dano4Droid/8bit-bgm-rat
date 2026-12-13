use super::*;
use crate::model::defaults::builtin_library;
use crate::model::tone::{Tone, Wave};

#[test]
fn library_with_duplicate_tone_ids_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.tones.push(Tone {
        id: 0,
        name: "dup".into(),
        wave: Wave::Triangle,
        attack: 0,
        decay: 0,
        sustain: 100,
        release: 0,
        vibrato: 0,
    });
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::DuplicateId {
            kind: "tone",
            id: 0
        })
    );
}

#[test]
fn library_without_tones_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.tones.clear();
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::EmptyField {
            context: "library".into(),
            field: "tones"
        })
    );
}

#[test]
fn drum_pattern_cell_without_an_instrument_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.drums[0].basic[0] = Some(15);
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::MissingDrumKey {
            context: "drum pattern 0".into(),
            key: 15
        })
    );
}

#[test]
fn preset_pointing_at_a_missing_chord_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.presets[0].chord = 999;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::MissingReference {
            context: "preset 0".into(),
            kind: "chord",
            id: 999
        })
    );
}

#[test]
fn chord_mask_without_required_or_tone_cell_is_rejected() {
    let mut library = builtin_library().unwrap();
    let mut chord = library.chords[0].clone();
    chord.entries[0] = crate::model::chord::ChordEntry::notes(
        0,
        crate::model::chord::ChordMask::parse("900000000009").unwrap(),
        None,
    );
    library.chords[0] = chord;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::MaskWithoutRequiredTone {
            context: "chord 0".into(),
            field: "notes"
        })
    );
}

#[test]
fn chord_repeat_must_point_backwards_and_cover_whole_bars() {
    let mut library = builtin_library().unwrap();
    let mut chord = library.chords[0].clone();
    chord.entries[1] = crate::model::chord::ChordEntry::repeat(16, 0);
    // Entry 0's span is 16 steps, so a 16-step repeat at loc 16 is legal.
    library.chords[0] = chord.clone();
    validate_library(&library).unwrap();

    let mut broken = chord.clone();
    broken.entries[1] = crate::model::chord::ChordEntry::repeat(17, 0);
    library.chords[0] = broken;
    assert!(matches!(
        validate_library(&library),
        Err(ValidationError::ChordRepeatSpan { .. })
    ));

    let mut broken = chord;
    broken.entries[1] = crate::model::chord::ChordEntry::repeat(16, 1);
    library.chords[0] = broken;
    assert!(matches!(
        validate_library(&library),
        Err(ValidationError::ChordRepeatOrder { target: 1, .. })
    ));
}

#[test]
fn chord_base_must_land_on_a_chord_tone_cell() {
    let mut library = builtin_library().unwrap();
    let mut chord = library.chords[0].clone();
    chord.entries[0].base = Some(1);
    library.chords[0] = chord;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::InvalidChordBase {
            context: "chord 0".into(),
            field: "base",
            base: 1
        })
    );
}

#[test]
fn out_of_order_entry_after_a_repeat_is_reported_without_panicking() {
    let mut library = builtin_library().unwrap();
    let mask = crate::model::chord::ChordMask::parse("209019030909").unwrap();
    library.chords[0].entries = vec![
        crate::model::chord::ChordEntry::notes(0, mask, None),
        crate::model::chord::ChordEntry::repeat(16, 0),
        crate::model::chord::ChordEntry::notes(2, mask, None),
    ];
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::UnsortedChordEntries {
            context: "chord 0".into()
        })
    );
}

#[test]
fn chord_entries_must_be_sorted_and_unique() {
    let mut library = builtin_library().unwrap();
    let mut chord = library.chords[0].clone();
    chord.entries.reverse();
    library.chords[0] = chord;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::UnsortedChordEntries {
            context: "chord 0".into()
        })
    );
}

#[test]
fn instrument_with_empty_sweep_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.instruments[0].notes.clear();
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::EmptyField {
            context: "instrument 0".into(),
            field: "notes"
        })
    );
}

#[test]
fn instrument_level_ranges_are_checked() {
    let mut library = builtin_library().unwrap();
    library.instruments[0].decay = TONE_TIME_MAX + 1;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::OutOfRange {
            context: "instrument 0".into(),
            field: "decay",
            value: 241,
            allowed: "0..=240"
        })
    );

    let mut library = builtin_library().unwrap();
    library.instruments[0].sustain = TONE_SUSTAIN_MAX + 1;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::OutOfRange {
            context: "instrument 0".into(),
            field: "sustain",
            value: 101,
            allowed: "0..=100"
        })
    );

    let mut library = builtin_library().unwrap();
    library.instruments[0].velocity = INSTRUMENT_VELOCITY_MAX + 1;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::OutOfRange {
            context: "instrument 0".into(),
            field: "velocity",
            value: 101,
            allowed: "0..=100"
        })
    );
}

#[test]
fn duplicate_instrument_keys_are_rejected() {
    let mut library = builtin_library().unwrap();
    library.instruments[1].key = library.instruments[0].key;
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::DuplicateInstrumentKey { key: 1 })
    );
}

#[test]
fn invalid_preset_layout_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.presets[0].layout = crate::model::layout::Layout {
        sub: true,
        drums: false,
        reverb: true,
    };
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::LayoutSubWithReverb {
            context: "preset 0".into()
        })
    );
}

#[test]
fn bass_degree_above_four_is_rejected() {
    let mut library = builtin_library().unwrap();
    library.bass[0].basic[1] = Some(5);
    assert_eq!(
        validate_library(&library),
        Err(ValidationError::OutOfRange {
            context: "bass pattern 0".into(),
            field: "cells",
            value: 5,
            allowed: "0..=4"
        })
    );
}

#[test]
fn the_builtin_library_is_valid() {
    validate_library(&builtin_library().unwrap()).unwrap();
}
