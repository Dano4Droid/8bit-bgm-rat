//! One-bar override and provenance rules at the generator seam: layout and row
//! precedence, chord-span resolution, merged-params validation and origin fields.

use super::regen_rows::{
    assert_bass_read, assert_drums_read, final_row_library, one_bar_pattern, with_rows,
};
use super::*;
use crate::generator::{FreezeSet, RegenerationInput, regenerate_bar};
use crate::model::chord::{Chord, ChordEntry, ChordSpan};
use crate::model::library::Library;
use crate::model::song::{Pattern, PatternOrigin};

pub(super) const DEFAULTS: Timing = Timing {
    speed: 216,
    meter: Meter { num: 4, den: 4 },
    step: 16,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    pattern: &Pattern,
    params: &GeneratorParams,
    library: &Library,
    chord: &Chord,
    seed: u64,
    freeze: FreezeSet,
    layout: Option<Layout>,
    rows: Option<(RowChoice, RowChoice)>,
) -> Result<Pattern, GeneratorError> {
    regenerate_bar(&RegenerationInput {
        pattern,
        params,
        rows,
        layout,
        library,
        song_chord: chord,
        seed,
        defaults: DEFAULTS,
        freeze,
        params_context: "origin.params",
    })
}

#[test]
fn layout_override_beats_source_layout_and_sets_the_result_layout_field() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::SUB_DRUMS);
    let source = one_bar_pattern(&library, &params, Layout::DRUMS, 5, "Layout");
    assert_eq!(source.layout, Some(Layout::DRUMS));

    let result = run(
        &source,
        &params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        Some(Layout::REVERB),
        None,
    )
    .expect("layout override regenerates");
    assert_eq!(result.layout, Some(Layout::REVERB));
    assert_eq!(
        result.origin.as_ref().unwrap().params.layout,
        Layout::REVERB
    );
    assert_eq!(result.steps[0].reverb.tone, Some(params.melo_tone));
    assert_eq!(result.steps[0].sub.tone, None);
    assert_eq!(result.steps[0].drums.tone, None);
    assert_eq!(result.steps[0].sub.note, LaneNote::Hold);
    assert_eq!(result.steps[0].drums.note, LaneNote::Hold);
    assert_eq!(result.steps[0].reverb.note, result.steps[15].melody.note);
}

#[test]
fn omitted_layout_preserves_the_source_layout_field_and_uses_effective_params() {
    let library = library();
    let chord = song_chord(&library);
    let params = params(&library, Layout::DRUMS);
    let source = one_bar_pattern(&library, &params, Layout::DRUMS, 5, "Keep");
    let mut reverb_params = params.clone();
    reverb_params.layout = Layout::REVERB;

    let result = run(
        &source,
        &reverb_params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("omitted layout regenerates");
    assert_eq!(result.layout, Some(Layout::DRUMS));
    assert_eq!(result.origin.as_ref().unwrap().params.layout, Layout::DRUMS);
    assert_eq!(result.steps[0].drums.tone, Some(15));
    assert_eq!(result.steps[0].reverb.tone, None);

    let mut originless = source.clone();
    originless.layout = None;
    let result = run(
        &originless,
        &reverb_params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("origin-less layout regenerates");
    assert_eq!(result.layout, None);
    assert_eq!(
        result.origin.as_ref().unwrap().params.layout,
        Layout::REVERB
    );
    assert_eq!(result.steps[0].reverb.tone, Some(reverb_params.melo_tone));
    assert_eq!(result.steps[0].drums.tone, None);
}

#[test]
fn rows_follow_override_then_origin_then_basic() {
    let (library, params) = final_row_library(Layout::SUB_DRUMS);
    let chord = library.chord(0).unwrap();
    let source = one_bar_pattern(&library, &params, Layout::SUB_DRUMS, 5, "Rows");
    let stored = with_rows(&source, RowChoice::Final, RowChoice::Basic);

    let from_origin = run(
        &stored,
        &params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("origin rows regenerate");
    let origin = from_origin.origin.as_ref().unwrap();
    assert_eq!(
        (origin.bass_row, origin.drums_row),
        (RowChoice::Final, RowChoice::Basic)
    );
    assert_bass_read(&from_origin.steps, RowChoice::Final);
    assert_drums_read(&from_origin.steps, RowChoice::Basic);

    let overridden = run(
        &stored,
        &params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        Some((RowChoice::Basic, RowChoice::Final)),
    )
    .expect("override rows regenerate");
    let origin = overridden.origin.as_ref().unwrap();
    assert_eq!(
        (origin.bass_row, origin.drums_row),
        (RowChoice::Basic, RowChoice::Final)
    );
    assert_bass_read(&overridden.steps, RowChoice::Basic);
    assert_drums_read(&overridden.steps, RowChoice::Final);

    let mut originless = source.clone();
    originless.origin = None;
    let fallback = run(
        &originless,
        &params,
        &library,
        chord,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("origin-less rows fall back to basic");
    let origin = fallback.origin.as_ref().unwrap();
    assert_eq!(
        (origin.bass_row, origin.drums_row),
        (RowChoice::Basic, RowChoice::Basic)
    );
    assert_bass_read(&fallback.steps, RowChoice::Basic);
    assert_drums_read(&fallback.steps, RowChoice::Basic);
}

#[test]
fn origin_provenance_records_seed_params_rows_and_sorted_deduplicated_entries() {
    let library = library();
    let chord = song_chord(&library);
    let mut source = one_bar_pattern(
        &library,
        &params(&library, Layout::SUB_DRUMS),
        Layout::SUB_DRUMS,
        5,
        "Prov",
    );
    source.id = 7;
    source.name = "Prov".to_owned();
    source.origin.as_mut().unwrap().entries = vec![5, 2, 5, 1];

    let mut merged = params(&library, Layout::SUB_DRUMS);
    merged.bass_quantize = 13;
    merged.melo_use16 = false;
    merged.melo_lowest_note = 31;
    merged.melo_density = 4;
    merged.transpose = 4;
    let mut expected_params = merged.clone();
    expected_params.layout = Layout::DRUMS;

    let result = run(
        &source,
        &merged,
        &library,
        chord,
        77,
        FreezeSet::default(),
        Some(Layout::DRUMS),
        Some((RowChoice::Basic, RowChoice::Final)),
    )
    .expect("provenance regeneration succeeds");
    assert_eq!(
        result.origin,
        Some(PatternOrigin {
            seed: 77,
            params: expected_params,
            bass_row: RowChoice::Basic,
            drums_row: RowChoice::Final,
            entries: vec![1, 2, 5],
        })
    );

    let mut originless = source.clone();
    originless.origin = None;
    let result = run(
        &originless,
        &merged,
        &library,
        chord,
        78,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("origin-less provenance regeneration succeeds");
    assert_eq!(result.origin.as_ref().unwrap().entries, Vec::<usize>::new());
}

#[test]
fn chord_spans_use_stored_spans_or_fallback_to_song_chord_entry_zero() {
    let library = library();
    let params = params(&library, Layout::NONE);
    let mut source = one_bar_pattern(&library, &params, Layout::NONE, 5, "Spans");
    source.chord_spans = vec![
        ChordSpan {
            loc: 0,
            notes: mask("209019030909"),
            base: None,
        },
        ChordSpan {
            loc: 8,
            notes: mask("901093090920"),
            base: Some(2),
        },
    ];
    let empty = Chord {
        id: 90,
        name: "Empty".into(),
        bars: 1,
        entries: Vec::new(),
    };
    let stored = run(
        &source,
        &params,
        &library,
        &empty,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("stored spans beat an empty song progression");
    assert_eq!(stored.chord_spans, source.chord_spans);

    source.chord_spans.clear();
    let fallback = Chord {
        id: 91,
        name: "Fallback".into(),
        bars: 1,
        entries: vec![ChordEntry::notes(0, mask("209019030909"), Some(0))],
    };
    let resolved = run(
        &source,
        &params,
        &library,
        &fallback,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect("empty spans fall back to entry zero");
    assert_eq!(
        resolved.chord_spans,
        vec![ChordSpan {
            loc: 0,
            notes: mask("209019030909"),
            base: Some(0),
        }]
    );

    let missing = Chord {
        id: 92,
        name: "Missing".into(),
        bars: 1,
        entries: Vec::new(),
    };
    let error = run(
        &source,
        &params,
        &library,
        &missing,
        6,
        FreezeSet::default(),
        None,
        None,
    )
    .expect_err("a missing progression entry fails before generation");
    assert_eq!(error, GeneratorError::NoEntry(92, 0));
}
