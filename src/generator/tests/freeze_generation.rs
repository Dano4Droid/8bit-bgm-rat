use super::freeze::{lane_cells, one_lane, run, run_all, sentinel_source};
use super::regen_rows::one_bar_pattern;
use super::*;
use crate::generator::{FreezeSet, FreezeToken, freeze_from_value, resolve_freeze};
use crate::model::song::{FORMAT_VERSION, SONG_FORMAT, Song};
use crate::model::step::{Lane, LaneStep};
use serde_json::json;

#[test]
fn frozen_melody_feeds_regenerated_reverb_and_sub_and_rejects_no_melody() {
    let library = library();
    let chord = song_chord(&library);
    let reverb_params = params(&library, Layout::DRUMS_REVERB);
    let mut source = one_bar_pattern(&library, &reverb_params, Layout::DRUMS_REVERB, 5, "Melody");
    let melody_notes = [
        LaneNote::Pitch(36),
        LaneNote::Rest,
        LaneNote::Hold,
        LaneNote::Pitch(40),
        LaneNote::Rest,
        LaneNote::Hold,
        LaneNote::Pitch(36),
        LaneNote::Rest,
        LaneNote::Hold,
        LaneNote::Pitch(43),
        LaneNote::Rest,
        LaneNote::Hold,
        LaneNote::Pitch(36),
        LaneNote::Rest,
        LaneNote::Hold,
        LaneNote::Pitch(40),
    ];
    for (step, note) in source.steps.iter_mut().zip(melody_notes) {
        step.melody = LaneStep {
            note,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
        step.reverb = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(5),
            volume: Some(5),
            gate: Some(5),
        };
    }
    let freeze = FreezeSet {
        melody: true,
        ..FreezeSet::default()
    };
    let result = run(&source, &reverb_params, &library, chord, 6, freeze)
        .expect("frozen melody regenerates reverb");
    for index in 0..PATTERN_STEPS {
        assert_eq!(result.steps[index].melody, source.steps[index].melody);
        assert_eq!(
            result.steps[index].reverb.note,
            source.steps[(index + PATTERN_STEPS - 1) % PATTERN_STEPS]
                .melody
                .note,
            "reverb step {index} trails the frozen melody"
        );
    }
    assert_ne!(
        lane_cells(&result, Lane::Reverb),
        lane_cells(&source, Lane::Reverb)
    );

    // Sub regenerates from the frozen melody, not from stored sub cells or a new melody.
    let sub_params = params(&library, Layout::SUB);
    let base = one_bar_pattern(&library, &sub_params, Layout::SUB, 5, "Base");
    let mut source_a = base.clone();
    source_a.name = "A".into();
    let mut source_b = base.clone();
    source_b.name = "B".into();
    let melody_a = [
        LaneNote::Pitch(36),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Pitch(40),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Pitch(36),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Pitch(43),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
    ];
    let melody_b = [
        LaneNote::Pitch(31),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Pitch(35),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Pitch(31),
        LaneNote::Rest,
        LaneNote::Rest,
        LaneNote::Rest,
    ];
    for (step, note) in source_a.steps.iter_mut().zip(melody_a) {
        step.melody = LaneStep {
            note,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
        step.sub = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(9),
            volume: Some(1),
            gate: Some(1),
        };
    }
    for (step, note) in source_b.steps.iter_mut().zip(melody_b) {
        step.melody = LaneStep {
            note,
            tone: Some(2),
            volume: Some(3),
            gate: Some(4),
        };
        step.sub = LaneStep {
            note: LaneNote::Pitch(1),
            tone: Some(9),
            volume: Some(1),
            gate: Some(1),
        };
    }
    let result_a = run(&source_a, &sub_params, &library, chord, 6, freeze)
        .expect("frozen melody A regenerates sub");
    let result_b = run(&source_b, &sub_params, &library, chord, 6, freeze)
        .expect("frozen melody B regenerates sub");
    assert_eq!(
        lane_cells(&result_a, Lane::Melody),
        lane_cells(&source_a, Lane::Melody)
    );
    assert_eq!(
        lane_cells(&result_b, Lane::Melody),
        lane_cells(&source_b, Lane::Melody)
    );
    assert_ne!(
        lane_cells(&result_a, Lane::Sub),
        lane_cells(&source_a, Lane::Sub)
    );
    assert_ne!(
        lane_cells(&result_a, Lane::Sub),
        lane_cells(&result_b, Lane::Sub),
        "sub follows the frozen melody input"
    );

    let mut silent = base;
    for step in &mut silent.steps {
        step.melody = LaneStep::hold();
    }
    let error = run(&silent, &sub_params, &library, chord, 6, freeze)
        .expect_err("frozen melody without a pitch note rejects");
    assert_eq!(error, GeneratorError::NoMelody);
    let channel_one = freeze_from_value(
        Some(&json!([1])),
        silent.layout.unwrap_or(sub_params.layout),
    )
    .unwrap();
    let error = run(&silent, &sub_params, &library, chord, 6, channel_one)
        .expect_err("channel 1 freezes melody and rejects no-melody");
    assert_eq!(error, GeneratorError::NoMelody);
}

#[test]
fn channel_aliases_behave_like_their_lane_names() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::SUB);
    let source = sentinel_source(&library, &params, Layout::SUB);
    let source_layout = source.layout.unwrap_or(params.layout);

    let melody_name = resolve_freeze(&[FreezeToken::Lane(Lane::Melody)], source_layout).unwrap();
    let melody_channel = freeze_from_value(Some(&json!([1])), source_layout).unwrap();
    assert_eq!(melody_name, melody_channel);
    let by_name = run(&source, &params, &library, chord, 6, melody_name).unwrap();
    let by_channel = run(&source, &params, &library, chord, 6, melody_channel).unwrap();
    assert_eq!(by_name, by_channel);

    let bass_name = resolve_freeze(&[FreezeToken::Lane(Lane::Bass)], source_layout).unwrap();
    let bass_channel = freeze_from_value(Some(&json!([2])), source_layout).unwrap();
    assert_eq!(bass_name, bass_channel);
    let by_name = run(&source, &params, &library, chord, 6, bass_name).unwrap();
    let by_channel = run(&source, &params, &library, chord, 6, bass_channel).unwrap();
    assert_eq!(by_name, by_channel);
}

#[test]
fn channel_resolution_uses_source_layout_not_a_layout_override() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::DRUMS);
    let source = sentinel_source(&library, &params, Layout::DRUMS);
    let source_layout = source.layout.unwrap_or(params.layout);
    assert_eq!(source_layout, Layout::DRUMS);

    let resolved = freeze_from_value(Some(&json!([4])), source_layout).unwrap();
    assert_eq!(resolved, one_lane(Lane::Sub));
    let overridden = freeze_from_value(Some(&json!([4])), Layout::SUB_DRUMS).unwrap();
    assert_eq!(overridden, one_lane(Lane::Drums));

    let result = run_all(
        &source,
        &params,
        &library,
        chord,
        6,
        resolved,
        Some(Layout::SUB_DRUMS),
    )
    .expect("source-layout channel resolution regenerates");
    assert_eq!(result.layout, Some(Layout::SUB_DRUMS));
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source, Lane::Sub),
        "source column 4 was sub, frozen even though the override renumbers it"
    );
    assert_ne!(
        lane_cells(&result, Lane::Drums),
        lane_cells(&source, Lane::Drums),
        "drums regenerate rather than freezing as the override column would"
    );
}

#[test]
fn inactive_source_lanes_selected_by_channel_still_freeze_stored_cells() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::NONE);
    let source = sentinel_source(&library, &params, Layout::NONE);
    let source_layout = source.layout.unwrap_or(params.layout);

    let sub = freeze_from_value(Some(&json!([3])), source_layout).unwrap();
    assert_eq!(sub, one_lane(Lane::Sub));
    let result = run(&source, &params, &library, chord, 6, sub).unwrap();
    assert_eq!(result.layout, Some(Layout::NONE));
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source, Lane::Sub)
    );
    assert_ne!(
        lane_cells(&result, Lane::Drums),
        lane_cells(&source, Lane::Drums)
    );

    let drums = freeze_from_value(Some(&json!([4])), source_layout).unwrap();
    assert_eq!(drums, one_lane(Lane::Drums));
    let result = run(&source, &params, &library, chord, 6, drums).unwrap();
    assert_eq!(result.layout, Some(Layout::NONE));
    assert_eq!(
        lane_cells(&result, Lane::Drums),
        lane_cells(&source, Lane::Drums)
    );
    assert_ne!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source, Lane::Sub)
    );
}

#[test]
fn frozen_lanes_stay_stored_when_the_result_layout_disables_them() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::SUB_DRUMS);
    let source = sentinel_source(&library, &params, Layout::SUB_DRUMS);
    let result = run_all(
        &source,
        &params,
        &library,
        chord,
        6,
        one_lane(Lane::Sub),
        Some(Layout::NONE),
    )
    .expect("layout-disabled frozen lane stays stored");
    assert_eq!(result.layout, Some(Layout::NONE));
    assert_eq!(result.origin.as_ref().unwrap().params.layout, Layout::NONE);
    assert_eq!(
        lane_cells(&result, Lane::Sub),
        lane_cells(&source, Lane::Sub)
    );

    let song_with = Song {
        format: SONG_FORMAT.into(),
        version: FORMAT_VERSION,
        libraries: library.clone(),
        metadata: Default::default(),
        generator: generator(&library, 1, 0),
        patterns: vec![result.clone()],
        arrangement: vec![result.id],
        playback: Default::default(),
    };
    let mut song_without = song_with.clone();
    for step in &mut song_without.patterns[0].steps {
        step.sub = LaneStep::hold();
    }
    assert_eq!(
        crate::tracker::compile::compile(&song_with).unwrap(),
        crate::tracker::compile::compile(&song_without).unwrap(),
        "the frozen disabled lane is inert in compile"
    );
}

#[test]
fn post_freeze_melody_stats_and_warnings_reflect_the_final_pattern() {
    use crate::model::melody::{melody_stats, melody_warnings};

    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::NONE);
    let mut source = one_bar_pattern(&library, &params, Layout::NONE, 5, "Lead");
    source.id = 7;
    for step in &mut source.steps {
        step.melody = LaneStep::hold();
    }
    source.steps[1].melody = LaneStep::pitch(30);
    source.steps[5].melody = LaneStep::pitch(32);
    source.steps[9].melody = LaneStep::pitch(30);
    let freeze = FreezeSet {
        melody: true,
        ..FreezeSet::default()
    };
    let result = run(&source, &params, &library, chord, 6, freeze).unwrap();
    let stats = melody_stats(&result);
    assert_eq!(stats.onsets, 3);
    assert_eq!(stats.pitches, vec![30, 32]);
    assert_eq!(
        melody_warnings(std::slice::from_ref(&result)),
        vec!["pattern 7 (Lead): sparse melody (3 onsets)".to_owned()]
    );

    let mut clean = source.clone();
    for step in &mut clean.steps {
        step.melody = LaneStep::hold();
    }
    clean.steps[0].melody = LaneStep::pitch(30);
    clean.steps[3].melody = LaneStep::pitch(32);
    clean.steps[7].melody = LaneStep::pitch(30);
    clean.steps[11].melody = LaneStep::pitch(35);
    let result = run(&clean, &params, &library, chord, 6, freeze).unwrap();
    let stats = melody_stats(&result);
    assert_eq!(stats.onsets, 4);
    assert_eq!(stats.pitches, vec![30, 32, 35]);
    assert!(melody_warnings(std::slice::from_ref(&result)).is_empty());
}
