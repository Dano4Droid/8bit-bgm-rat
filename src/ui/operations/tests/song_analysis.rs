//! `analyze_song` at the operation seam: the four sections, shared duration,
//! chord decoding, melody warnings (including the analysis-only
//! concentrated-onsets rule), drum-fill provenance, loop seams and
//! side-effect freedom.

use super::app_with_pattern;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::{DrumKey, LaneNote};
use crate::model::song::{
    GeneratorParams, PATTERN_STEPS, Pattern, PatternOrigin, RowChoice, SongGenerator,
};
use crate::model::step::{Meter, Step};
use crate::ui::App;
use crate::ui::operations::song_analysis;
use crate::ui::operations::song_analysis::SongAnalysis;
use crate::ui::operations::{OperationOutput, OperationRequest, execute};
use crate::ui::test_support::{full_song_compiles, reset_full_song_compiles};

fn blank_pattern(id: PatternId, name: &str) -> Pattern {
    Pattern {
        id,
        name: name.to_owned(),
        chord_spans: Vec::new(),
        layout: None,
        origin: None,
        steps: vec![Step::empty(); PATTERN_STEPS],
    }
}

fn chord_span(loc: u8, mask: &str, base: Option<u8>) -> ChordSpan {
    ChordSpan {
        loc,
        notes: ChordMask::parse(mask).expect("test mask"),
        base,
    }
}

fn set_melody(pattern: &mut Pattern, notes: &[(usize, LaneNote)]) {
    for (step, note) in notes {
        pattern.steps[*step].melody.note = *note;
    }
}

fn origin_for(generator: &SongGenerator, layout: Layout, drums_row: RowChoice) -> PatternOrigin {
    let mut params = GeneratorParams::from(generator);
    params.layout = layout;
    PatternOrigin {
        seed: 42,
        params,
        bass_row: RowChoice::Basic,
        drums_row,
        entries: Vec::new(),
    }
}

fn analyzed(app: &mut App) -> SongAnalysis {
    let output = execute(app, OperationRequest::AnalyzeSong).expect("analysis read");
    assert_eq!(output.summary(), None, "reads carry no summary");
    let OperationOutput::SongAnalyzed(analysis) = output else {
        panic!("expected an analysis result");
    };
    analysis
}

fn measurable_app() -> (tempfile::TempDir, App, PatternId) {
    let (directory, mut app, id) = app_with_pattern();
    let song = app.song.as_mut().expect("open song");
    song.generator.speed = 240;
    song.generator.step = 16;
    song.generator.meter = Meter { num: 4, den: 4 };
    song.arrangement = vec![id];
    song.playback.play_start = 0;
    song.playback.play_end = 0;
    song.playback.looping = true;
    app.mark_edited();
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    (directory, app, id)
}

#[test]
fn analyze_without_an_open_song_is_not_found() {
    let (_directory, mut app, _id) = app_with_pattern();
    app.song = None;

    let error = execute(&mut app, OperationRequest::AnalyzeSong).expect_err("no open song refuses");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn analysis_is_side_effect_free_and_takes_no_snapshot() {
    let (_directory, mut app, _id) = measurable_app();
    let undo_before = app.undo.len();
    let redo_before = app.redo.len();
    let history_before = app.chat.history.len();

    analyzed(&mut app);

    assert_eq!(app.undo.len(), undo_before);
    assert_eq!(app.redo.len(), redo_before);
    assert_eq!(app.chat.history.len(), history_before);
    assert!(!app.dirty);
}

#[test]
fn empty_pool_and_arrangement_return_empty_sections_with_null_duration() {
    let (_directory, mut app, _id) = app_with_pattern();
    let song = app.song.as_mut().expect("open song");
    song.patterns.clear();
    song.arrangement.clear();
    app.mark_edited();

    let analysis = analyzed(&mut app);
    assert!(analysis.duration.is_none());
    assert!(analysis.patterns.is_empty());
    assert!(analysis.arrangement.is_empty());
    assert!(analysis.loop_seam.is_none());
}

#[test]
fn non_empty_pool_with_empty_arrangement_still_lists_patterns() {
    let (_directory, mut app, id) = app_with_pattern();
    let name = app.song.as_ref().expect("song").patterns[0].name.clone();

    let analysis = analyzed(&mut app);
    assert!(
        analysis.duration.is_none(),
        "empty arrangement unmeasurable"
    );
    assert!(analysis.loop_seam.is_none());
    assert!(analysis.arrangement.is_empty());
    assert_eq!(analysis.patterns.len(), 1);
    assert_eq!(analysis.patterns[0].id, id);
    assert_eq!(analysis.patterns[0].name, name);
    assert_eq!(analysis.patterns[0].chord, None);
    assert_eq!(analysis.patterns[0].melody_onsets, 0);
    assert!(analysis.patterns[0].melody_pitches.is_empty());
    assert_eq!(
        analysis.patterns[0].warnings,
        [format!("pattern {id} ({name}): melody lane empty")]
    );
}

#[test]
fn duration_matches_get_song_duration_when_measurable() {
    let (_directory, mut app, _id) = measurable_app();

    let analysis = analyzed(&mut app);
    let output = execute(&mut app, OperationRequest::GetSongDuration).expect("duration read");
    let OperationOutput::SongDuration(facts) = output else {
        panic!("expected a duration result");
    };
    assert_eq!(analysis.duration.as_ref(), Some(&facts));
}

#[test]
fn invalid_play_ranges_null_duration_and_seam_but_keep_the_read() {
    for (start, end) in [(1, 0), (0, 7)] {
        let (_directory, mut app, _id) = measurable_app();
        let song = app.song.as_mut().expect("song");
        song.playback.play_start = start;
        song.playback.play_end = end;
        app.mark_edited();

        let analysis = analyzed(&mut app);
        assert!(analysis.duration.is_none(), "{start}..={end}");
        assert!(analysis.loop_seam.is_none(), "{start}..={end}");
        assert_eq!(analysis.patterns.len(), 1, "patterns still listed");
    }
}

#[test]
fn uncompilable_song_nulls_only_the_duration() {
    let (_directory, mut app, id) = app_with_pattern();
    let name = app.song.as_ref().expect("song").patterns[0].name.clone();
    app.song.as_mut().expect("song").arrangement = vec![999];
    app.mark_edited();

    let analysis = analyzed(&mut app);
    assert!(analysis.duration.is_none());
    assert_eq!(analysis.patterns.len(), 1);
    assert_eq!(analysis.patterns[0].id, id);
    assert_eq!(analysis.arrangement.len(), 1);
    assert_eq!(analysis.arrangement[0].pattern_id, 999);
    assert_eq!(analysis.arrangement[0].name, "", "dangling name is blank");
    assert!(!analysis.arrangement[0].drum_fill);
    assert!(
        analysis.arrangement[0].name != name,
        "the dangling slot never borrows another pattern"
    );
}

#[test]
fn patterns_report_the_lowest_span_symbol_counts_and_pitches() {
    let (_directory, mut app, id) = app_with_pattern();
    let mut lead = blank_pattern(id, "Lead");
    // Stored out of order: the lowest-loc span is the Am, not the C.
    lead.chord_spans = vec![
        chord_span(8, "209019030909", None),
        chord_span(0, "109039090209", None),
    ];
    set_melody(
        &mut lead,
        &[
            (0, LaneNote::Pitch(36)),
            (1, LaneNote::Pitch(40)),
            (2, LaneNote::Pitch(36)),
            (3, LaneNote::Pitch(41)),
            (4, LaneNote::Pitch(36)),
            (5, LaneNote::Hold),
            (6, LaneNote::Rest),
            (7, LaneNote::DrumKey(DrumKey::new(1).expect("drum key"))),
        ],
    );
    let empty = blank_pattern(9, "Empty");
    app.song.as_mut().expect("song").patterns = vec![lead, empty];
    app.mark_edited();

    let analysis = analyzed(&mut app);
    let lead = &analysis.patterns[0];
    assert_eq!(lead.id, id);
    assert_eq!(lead.name, "Lead");
    assert_eq!(lead.chord.as_deref(), Some("Am"));
    assert_eq!(lead.melody_onsets, 5, "holds, rests and drum keys excluded");
    assert_eq!(lead.melody_pitches, [36, 40, 41]);
    assert_eq!(
        lead.warnings,
        [format!(
            "pattern {id} (Lead): concentrated melody (all onsets in steps 0-4)"
        )]
    );

    let empty = &analysis.patterns[1];
    assert_eq!(empty.chord, None, "no spans decode to null");
    assert_eq!(empty.melody_onsets, 0);
    assert!(empty.melody_pitches.is_empty());
    assert_eq!(
        empty.warnings,
        ["pattern 9 (Empty): melody lane empty".to_owned()]
    );
}

#[test]
fn warning_categories_keep_the_shipped_precedence_and_add_concentrated() {
    use crate::model::melody::melody_warning;
    use LaneNote::Pitch as P;

    let empty = blank_pattern(1, "Empty");
    let mut single = blank_pattern(2, "Single");
    set_melody(
        &mut single,
        &[(0, P(36)), (1, P(36)), (2, P(36)), (3, P(36))],
    );
    let mut sparse = blank_pattern(3, "Sparse");
    set_melody(&mut sparse, &[(0, P(36)), (1, P(40))]);
    let mut concentrated = blank_pattern(4, "Concentrated");
    set_melody(
        &mut concentrated,
        &[(0, P(36)), (1, P(40)), (2, P(36)), (3, P(41))],
    );
    let mut spread = blank_pattern(5, "Spread");
    set_melody(
        &mut spread,
        &[(0, P(36)), (1, P(40)), (2, P(36)), (8, P(41))],
    );
    // Generation keeps its shipped three-rule contract; concentrated-onsets
    // exists only on the analysis surface.
    assert_eq!(melody_warning(&concentrated), None);

    let (_directory, mut app, _id) = app_with_pattern();
    app.song.as_mut().expect("song").patterns = vec![empty, single, sparse, concentrated, spread];
    app.mark_edited();

    let analysis = analyzed(&mut app);
    let warnings: Vec<&str> = analysis
        .patterns
        .iter()
        .flat_map(|pattern| pattern.warnings.iter().map(String::as_str))
        .collect();
    assert_eq!(
        warnings,
        [
            "pattern 1 (Empty): melody lane empty",
            "pattern 2 (Single): single-pitch melody",
            "pattern 3 (Sparse): sparse melody (2 onsets)",
            "pattern 4 (Concentrated): concentrated melody (all onsets in steps 0-4)",
        ]
    );
}

#[test]
fn arrangement_drum_fill_follows_stored_origin_and_generation_layout() {
    let (_directory, mut app, id) = app_with_pattern();
    let generator = app.song.as_ref().expect("song").generator.clone();
    let mut drums = blank_pattern(id, "Drums");
    drums.origin = Some(origin_for(&generator, Layout::DRUMS, RowChoice::Final));
    let mut drumless = blank_pattern(7, "Drumless");
    drumless.origin = Some(origin_for(&generator, Layout::NONE, RowChoice::Final));
    let mut handmade = blank_pattern(8, "Handmade");
    handmade.origin = None;

    let song = app.song.as_mut().expect("song");
    song.patterns = vec![drums, drumless, handmade];
    song.arrangement = vec![id, id, 7, 8, 999];
    // A later generator-layout edit never changes what generation baked.
    song.generator.layout.drums = true;
    app.mark_edited();

    let analysis = analyzed(&mut app);
    let slots = &analysis.arrangement;
    assert_eq!(slots.len(), 5);
    assert!(slots[0].drum_fill, "final row with drums active");
    assert!(
        slots[1].drum_fill,
        "same value for every slot of the pattern"
    );
    assert!(!slots[2].drum_fill, "drumless generation stays false");
    assert!(!slots[3].drum_fill, "no origin stores no final row");
    assert!(!slots[4].drum_fill, "dangling slot");
    assert_eq!(slots[2].name, "Drumless");
    assert_eq!(slots[4].name, "");
}

#[test]
fn loop_seam_follows_the_play_range_and_last_first_spans() {
    let (_directory, mut app, _id) = app_with_pattern();
    let mut departing = blank_pattern(0, "Departing");
    departing.chord_spans = vec![
        chord_span(0, "209019030909", None),
        chord_span(8, "109039090209", None),
    ];
    let mut arriving = blank_pattern(2, "Arriving");
    arriving.chord_spans = vec![
        chord_span(0, "109039090209", None),
        chord_span(8, "209019030909", None),
    ];
    let filler = blank_pattern(1, "Filler");
    let song = app.song.as_mut().expect("song");
    song.patterns = vec![departing, filler, arriving];
    song.arrangement = vec![1, 2, 0];
    song.playback.play_start = 1;
    song.playback.play_end = 2;
    song.playback.looping = true;
    app.mark_edited();

    let analysis = analyzed(&mut app);
    let seam = analysis.loop_seam.expect("Am -> Am seam");
    assert_eq!(seam.from_slot, 2);
    assert_eq!(seam.to_slot, 1);
    assert_eq!(seam.warning, "same chord (Am) across loop seam");

    // A different arriving chord clears the finding.
    app.song.as_mut().expect("song").patterns[2].chord_spans[0] =
        chord_span(0, "209019030909", None);
    app.mark_edited();
    assert!(analyzed(&mut app).loop_seam.is_none());

    // Looping off and an invalid range are both silent.
    let song = app.song.as_mut().expect("song");
    song.patterns[2].chord_spans[0] = chord_span(0, "109039090209", None);
    song.playback.looping = false;
    app.mark_edited();
    assert!(analyzed(&mut app).loop_seam.is_none());
    app.song.as_mut().expect("song").playback.looping = true;
    app.song.as_mut().expect("song").playback.play_end = 7;
    app.mark_edited();
    assert!(analyzed(&mut app).loop_seam.is_none());

    // The departing pattern's *last* span decides: removing the arriving
    // pattern's spans also clears the finding.
    app.song.as_mut().expect("song").playback.play_end = 2;
    app.song.as_mut().expect("song").patterns[2]
        .chord_spans
        .clear();
    app.mark_edited();
    assert!(analyzed(&mut app).loop_seam.is_none());
}

#[test]
fn loop_seam_is_pure_compile_free_and_matches_analysis_during_compile_failure() {
    let (_directory, mut app, id) = measurable_app();
    let song = app.song.as_mut().expect("song");
    let pattern = song
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern");
    pattern.chord_spans = vec![chord_span(0, "109039090209", None)];
    song.libraries.tones.clear();
    app.mark_edited();
    reset_full_song_compiles();

    let seam = song_analysis::loop_seam(app.song.as_ref().expect("song"))
        .expect("Am loop seam is independent of compilation");
    assert_eq!(
        full_song_compiles(),
        0,
        "the pure seam calculation invokes no compile"
    );

    let analysis = analyzed(&mut app);
    assert!(
        analysis.duration.is_none(),
        "compile failure nulls duration"
    );
    assert_eq!(analysis.loop_seam.as_ref(), Some(&seam));
    assert_eq!(
        full_song_compiles(),
        1,
        "analysis attempts the compile once"
    );
    assert_eq!(analyzed(&mut app), analysis);
    assert_eq!(
        full_song_compiles(),
        1,
        "repeated read reuses the cached failure"
    );
}
