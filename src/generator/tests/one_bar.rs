//! One-bar generation tests.

use super::*;

#[test]
fn one_bar_pattern_is_self_contained_even_with_sub_and_drums() {
    let library = library();
    let params = params(&library, Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::SUB_DRUMS,
        5,
        timing,
        timing,
        "One",
    )
    .expect("one-bar generation succeeds");
    assert_eq!(pattern.steps.len(), PATTERN_STEPS);
    assert_eq!(pattern.layout, Some(Layout::SUB_DRUMS));
    // A new one-bar pattern records basic rows, while its parameter snapshot still
    // carries the whole-song final start bars it was generated under.
    let origin = pattern.origin.as_ref().unwrap();
    assert_eq!(origin.bass_row, RowChoice::Basic);
    assert_eq!(origin.drums_row, RowChoice::Basic);
    assert_eq!(origin.params.bass_final_bar, 8);
    assert_eq!(origin.params.drums_final_bar, 4);
    let step = &pattern.steps[0];
    assert_eq!(step.melody.tone, Some(params.melo_tone));
    assert_eq!(step.sub.tone, Some(params.sub_tone));
    assert_eq!(step.sub.volume, Some(4));
    assert_eq!(step.drums.tone, Some(15));
    assert_eq!(step.drums.volume, Some(5));
    assert_eq!(step.drums.gate, Some(15));
    assert_eq!(step.speed, None);
}

#[test]
fn one_bar_regeneration_of_an_empty_span_pattern_uses_the_song_chord() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let mut pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::NONE,
        3,
        timing,
        timing,
        "Empty",
    )
    .expect("one-bar generation succeeds");
    pattern.chord_spans.clear();
    pattern.origin = None;
    let regenerated = regenerate_pattern(&pattern, &params, &library, chord, 4, timing)
        .expect("fallback span regenerates");
    assert_eq!(regenerated.chord_spans.len(), 1);
    assert_eq!(regenerated.chord_spans[0].loc, 0);
}

#[test]
fn rebuild_keeps_the_melody_and_rerolls_the_accompaniment() {
    let library = library();
    let params = params(&library, Layout::DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::DRUMS,
        11,
        timing,
        timing,
        "Keep",
    )
    .expect("one-bar generation succeeds");
    let melody: Vec<_> = pattern.steps.iter().map(|step| step.melody).collect();

    let rebuilt =
        crate::generator::rebuild_accompaniment(&pattern, &params, &library, chord, 12, timing)
            .expect("rebuild succeeds");
    let kept: Vec<_> = rebuilt.steps.iter().map(|step| step.melody).collect();
    assert_eq!(kept, melody);
    assert_eq!(rebuilt.origin.as_ref().unwrap().seed, 12);
    let again =
        crate::generator::rebuild_accompaniment(&pattern, &params, &library, chord, 12, timing)
            .expect("rebuild is deterministic");
    assert_eq!(rebuilt.steps, again.steps);
}

#[test]
fn rebuild_is_refused_without_a_melody() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let mut pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::NONE,
        1,
        timing,
        timing,
        "Silent",
    )
    .expect("one-bar generation succeeds");
    for step in &mut pattern.steps {
        step.melody = crate::model::step::LaneStep::hold();
    }
    let error =
        crate::generator::rebuild_accompaniment(&pattern, &params, &library, chord, 2, timing)
            .expect_err("no melody to keep");
    assert_eq!(error, GeneratorError::NoMelody);
}

#[test]
fn one_bar_timing_overrides_are_written_only_when_they_differ() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let chord = library.chord(0).unwrap();
    let defaults = Timing::from(&params);
    let form = Timing {
        speed: 192,
        meter: Meter { num: 3, den: 4 },
        step: 8,
    };
    let pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::NONE,
        2,
        form,
        defaults,
        "Timed",
    )
    .expect("one-bar generation succeeds");
    assert_eq!(pattern.steps[0].speed, Some(192));
    assert_eq!(pattern.steps[0].meter, Some(Meter { num: 3, den: 4 }));
    assert_eq!(pattern.steps[0].step, Some(8));

    let pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::NONE,
        2,
        defaults,
        defaults,
        "Timed",
    )
    .expect("one-bar generation succeeds");
    assert_eq!(pattern.steps[0].speed, None);
    assert_eq!(pattern.steps[0].meter, None);
    assert_eq!(pattern.steps[0].step, None);
}

#[test]
fn generate_pattern_uses_the_chosen_reverb_layout_over_the_song_default() {
    let library = library();
    let params = params(&library, Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::REVERB,
        6,
        timing,
        timing,
        "Reverb",
    )
    .expect("one-bar generation succeeds");
    assert_eq!(pattern.layout, Some(Layout::REVERB));
    assert_eq!(
        pattern.origin.as_ref().unwrap().params.layout,
        Layout::REVERB
    );
    assert_eq!(pattern.steps[0].reverb.tone, Some(params.melo_tone));
    for index in 0..PATTERN_STEPS {
        let previous = pattern.steps[(index + PATTERN_STEPS - 1) % PATTERN_STEPS]
            .melody
            .note;
        assert_eq!(pattern.steps[index].reverb.note, previous);
    }
    assert_eq!(pattern.steps[0].sub.tone, None);
    assert_eq!(pattern.steps[0].drums.tone, None);
}

#[test]
fn a_derived_root_is_not_stored_as_an_explicit_span_base() {
    let mut library = library();
    // No `2` cell, so the derived root is 0, which is not a chord-tone cell.
    library.chords.push(motif(
        94,
        1,
        vec![ChordEntry::notes(0, mask("000010000000"), None)],
    ));
    let mut basic = [None; 16];
    basic[0] = Some(1);
    library.bass.push(BassPattern {
        id: 94,
        name: "Test bass".into(),
        basic,
        final_row: [None; 16],
    });
    let mut generator = generator(&library, 1, 94);
    generator.bass = 94;
    let song = generate_song(&generator, &library).expect("generation succeeds");
    for pattern in &song.patterns {
        for span in &pattern.chord_spans {
            assert_eq!(span.base, None);
            assert!(
                span.base.is_none_or(|base| span.notes.base_fits(base)),
                "a stored base must be a chord-tone cell"
            );
        }
    }
    let pattern = &song.patterns[0];
    let params = pattern.origin.as_ref().unwrap().params.clone();
    let regenerated = regenerate_pattern(
        pattern,
        &params,
        &library,
        song_chord(&library),
        1,
        Timing::from(&generator),
    )
    .expect("regeneration accepts the stored span");
    assert_eq!(regenerated.chord_spans[0].base, None);
}

#[test]
fn seed_rule_prefers_the_origin_and_falls_back_to_the_song_seed() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let chord = library.chord(0).unwrap();
    let timing = Timing::from(&params);
    let mut pattern = generate_pattern(
        chord,
        0,
        &params,
        &library,
        Layout::NONE,
        100,
        timing,
        timing,
        "Seed",
    )
    .expect("one-bar generation succeeds");
    assert_eq!(crate::generator::next_seed(&pattern, false, 7), 101);
    assert_eq!(crate::generator::next_seed(&pattern, true, 7), 100);
    pattern.origin = None;
    assert_eq!(crate::generator::next_seed(&pattern, false, 7), 8);
    assert_eq!(crate::generator::next_seed(&pattern, true, 7), 7);
}
