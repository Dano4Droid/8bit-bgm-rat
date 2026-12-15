//! No-hang and error generation tests.

use super::*;

#[test]
fn bounded_bass_search_returns_a_named_error() {
    let mut library = library();
    let chord = motif(
        90,
        1,
        vec![ChordEntry::notes(0, mask("010000000900"), None)],
    );
    library.chords.push(chord);
    let mut basic = [None; 16];
    basic[0] = Some(1);
    library.bass.push(BassPattern {
        id: 90,
        name: "Test bass".into(),
        basic,
        final_row: [None; 16],
    });
    let mut params = params(&library, Layout::NONE);
    params.chord = 90;
    params.bass = 90;

    let error = generate_pattern(
        &library.chords.last().unwrap().clone(),
        0,
        &params,
        &library,
        Layout::NONE,
        1,
        Timing::from(&params),
        Timing::from(&params),
        "T",
    )
    .expect_err("no degree-1 note matches the mask");
    match error {
        GeneratorError::NoValidBass { bar, degree, .. } => {
            assert_eq!(bar, 0);
            assert_eq!(degree, 1);
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn rhythm_draws_are_capped_instead_of_hanging() {
    let mut library = library();
    let mut steps = [crate::model::rhythm::RhythmCell::Onset; 16];
    steps[1] = crate::model::rhythm::RhythmCell::Onset;
    library.rhythms = vec![crate::model::rhythm::Rhythm {
        id: 0,
        name: "16ths".into(),
        steps,
    }];
    let params = params(&library, Layout::NONE);
    let progression = motif(
        92,
        1,
        vec![ChordEntry::notes(0, mask("209019030909"), None)],
    );
    let specs = song_span_specs(&progression, 16).unwrap();
    let mut engine = Engine::new(params, &library, specs, 16, 1).unwrap();
    let error = crate::generator::rhythm::get_rhythm_set(&mut engine, false, false)
        .expect_err("16th-note rhythms are rejected when use16 is off");
    assert_eq!(error, GeneratorError::NoValidRhythm);
}

#[test]
fn a_chord_mask_without_an_eligible_cell_errors_instead_of_hanging() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let error = crate::generator::chords::make_chord_notes(&[0; 12], &params, Layout::NONE)
        .expect_err("an empty mask has no candidate");
    assert!(matches!(error, GeneratorError::NoChordNotes { .. }));
}

#[test]
fn melody_retries_are_capped_instead_of_hanging() {
    let library = library();
    let params = params(&library, Layout::NONE);
    // The first span lasts one step and needs two pitch classes, which a single melody
    // note can never supply; the second span is final and unvalidated.
    let specs = vec![
        crate::generator::spans::SpanSpec {
            loc: 0,
            notes: mask("110000000000"),
            base: None,
            repeat: None,
            entry_index: None,
        },
        crate::generator::spans::SpanSpec {
            loc: 1,
            notes: mask("200000000000"),
            base: None,
            repeat: None,
            entry_index: None,
        },
    ];
    let mut engine = Engine::new(params, &library, specs, 16, 3).unwrap();
    let error = engine
        .regenerate_melody_within(20)
        .expect_err("one step cannot cover two required pitch classes");
    assert_eq!(error, GeneratorError::NoValidMelody(20));
}

#[test]
fn empty_tone_library_fails_before_writing_anything() {
    let mut library = library();
    library.tones.clear();
    let generator = generator(&library, 2, 0);
    let error = generate_song(&generator, &library).expect_err("no tones to resolve");
    assert_eq!(error, GeneratorError::NoTone);

    let params = params(&library, Layout::NONE);
    let chord = motif(0, 1, vec![ChordEntry::notes(0, mask("209019030909"), None)]);
    let timing = Timing::from(&params);
    let error = generate_pattern(
        &chord,
        0,
        &params,
        &library,
        Layout::NONE,
        1,
        timing,
        timing,
        "NoTone",
    )
    .expect_err("no tones to resolve");
    assert_eq!(error, GeneratorError::NoTone);
}

#[test]
fn sub_scan_terminates_on_all_rest_lanes() {
    let library = library();
    let params = params(&library, Layout::SUB);
    let progression = motif(
        95,
        1,
        vec![ChordEntry::notes(0, mask("209019030909"), None)],
    );
    let specs = song_span_specs(&progression, 16).unwrap();
    let mut engine = Engine::new(params, &library, specs, 16, 1).unwrap();
    engine.melody = vec![Some(-1); 16];
    engine.bass = vec![Some(-1); 16];
    engine.sub = vec![Some(-2); 16];
    engine
        .generate_sub_melody()
        .expect("an all-rest timeline skips sub placement instead of looping");
}
