//! One-bar generation: Generate pattern, Regenerate selected pattern, Rebuild
//! accompaniment. All three are deterministic in their seed and never touch the pattern
//! they start from on failure.

use crate::model::chord::{Chord, ChordSpan};
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::song::{GeneratorParams, PATTERN_STEPS, Pattern, PatternOrigin, RowChoice};

use super::engine::Engine;
use super::spans::{SpanSpec, entry_span_specs, pattern_span_specs};
use super::steps::{LaneRows, TimingOverrides, build_steps, lane_tones, melody_values};
use super::{GeneratorError, Timing};

/// One-bar generation has no song-bar context, so both lanes read the `basic` row and
/// record `Basic` provenance.
const BASIC_ROWS: (RowChoice, RowChoice) = (RowChoice::Basic, RowChoice::Basic);

/// The bass and drums rows a single-pattern action must read: the pattern's stored
/// choices, or `Basic`/`Basic` when it has no origin (hand-made or pre-provenance).
/// The parameter snapshot's whole-song final start bars never decide this.
fn stored_rows(pattern: &Pattern) -> (RowChoice, RowChoice) {
    pattern
        .origin
        .as_ref()
        .map_or(BASIC_ROWS, |origin| (origin.bass_row, origin.drums_row))
}

/// The previous pattern's stored entries, for carrying into a fresh origin:
/// ascending and deduplicated, and empty (unknown) when it has no origin or
/// recorded none. Stored provenance is carried forward, never re-derived.
fn provenance_entries(pattern: &Pattern) -> Vec<usize> {
    let mut entries = pattern
        .origin
        .as_ref()
        .map_or_else(Vec::new, |origin| origin.entries.clone());
    entries.sort_unstable();
    entries.dedup();
    entries
}

/// Generate a one-bar pattern from the selected progression entry.
///
/// A `repeat` entry resolves to its target's mask and base first. The pattern stores the
/// chosen layout and its step-0 timing overrides when the form differs from the song
/// defaults. It records `Basic` for both regen rows and the selected entry as the
/// pattern's sole stored provenance entry, and ignores the whole-song final
/// start bars in `params`: one-bar generation has no song-bar context.
#[allow(clippy::too_many_arguments)]
pub fn generate_pattern(
    progression: &Chord,
    entry: usize,
    params: &GeneratorParams,
    library: &Library,
    layout: Layout,
    seed: u64,
    form: Timing,
    defaults: Timing,
    name: &str,
) -> Result<Pattern, GeneratorError> {
    layout.validate()?;
    let specs = entry_span_specs(progression, entry)?;
    run_bar(
        &specs,
        params,
        library,
        layout,
        seed,
        TimingOverrides::between(form, defaults),
        name,
        None,
        BASIC_ROWS,
        vec![entry],
    )
}

/// Fresh deterministic one-bar generation from a pattern's stored spans and settings.
///
/// The caller supplies the effective params (origin params plus any overlay overrides),
/// the current song chord progression for an empty-span fallback, and the new seed
/// (`origin.seed + 1` for a re-roll, or the same seed for `Ctrl+Shift+R`). The rows read
/// are the pattern's stored regen rows: see `stored_rows`. The fresh origin carries
/// the pattern's stored entries forward unchanged: see `provenance_entries`.
pub fn regenerate_pattern(
    pattern: &Pattern,
    params: &GeneratorParams,
    library: &Library,
    song_chord: &Chord,
    seed: u64,
    defaults: Timing,
) -> Result<Pattern, GeneratorError> {
    let (specs, stored) = resolve_spans(pattern, song_chord)?;
    let layout = pattern.layout.unwrap_or(params.layout);
    layout.validate()?;
    let form = Timing::from(params);
    let mut fresh = run_bar(
        &specs,
        params,
        library,
        layout,
        seed,
        TimingOverrides::between(form, defaults),
        &pattern.name,
        None,
        stored_rows(pattern),
        provenance_entries(pattern),
    )?;
    fresh.id = pattern.id;
    fresh.name = pattern.name.clone();
    fresh.layout = pattern.layout;
    fresh.chord_spans = stored;
    Ok(fresh)
}

/// Keep every melody step, re-roll bass, drums, sub and reverb from the kept melody.
///
/// The rows read are the pattern's stored regen rows (`stored_rows`), carried into the
/// new origin along with the pattern's stored entries (`provenance_entries`);
/// melody, sub and reverb follow their existing rebuild behaviour.
pub fn rebuild_accompaniment(
    pattern: &Pattern,
    params: &GeneratorParams,
    library: &Library,
    song_chord: &Chord,
    seed: u64,
    defaults: Timing,
) -> Result<Pattern, GeneratorError> {
    let melody = melody_values(&pattern.steps);
    if !melody.iter().any(|note| note.is_some_and(|note| note >= 0)) {
        return Err(GeneratorError::NoMelody);
    }
    let (specs, _) = resolve_spans(pattern, song_chord)?;
    let layout = pattern.layout.unwrap_or(params.layout);
    layout.validate()?;
    let form = Timing::from(params);
    let rows = stored_rows(pattern);
    let entries = provenance_entries(pattern);
    let generated = run_bar(
        &specs,
        params,
        library,
        layout,
        seed,
        TimingOverrides::between(form, defaults),
        &pattern.name,
        Some(&melody),
        rows,
        entries.clone(),
    )?;

    let mut result = pattern.clone();
    for (index, step) in result.steps.iter_mut().enumerate() {
        let source = &generated.steps[index];
        step.bass = source.bass;
        if layout.sub {
            step.sub = source.sub;
        }
        if layout.drums {
            step.drums = source.drums;
        }
        if layout.reverb {
            step.reverb = source.reverb;
        }
    }
    let mut effective = params.clone();
    effective.layout = layout;
    result.origin = Some(PatternOrigin {
        seed,
        params: effective,
        bass_row: rows.0,
        drums_row: rows.1,
        entries,
    });
    Ok(result)
}

/// The pattern's spans, plus the stored list (falling back to the progression's first entry).
fn resolve_spans(
    pattern: &Pattern,
    song_chord: &Chord,
) -> Result<(Vec<SpanSpec>, Vec<ChordSpan>), GeneratorError> {
    if pattern.chord_spans.is_empty() {
        let specs = entry_span_specs(song_chord, 0)?;
        let stored = stored_spans(&specs);
        Ok((specs, stored))
    } else {
        Ok((
            pattern_span_specs(&pattern.chord_spans),
            pattern.chord_spans.clone(),
        ))
    }
}

fn stored_spans(specs: &[SpanSpec]) -> Vec<ChordSpan> {
    specs
        .iter()
        .map(|spec| ChordSpan {
            loc: spec.loc as u8,
            notes: spec.notes,
            base: spec.base,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn run_bar(
    specs: &[SpanSpec],
    params: &GeneratorParams,
    library: &Library,
    layout: Layout,
    seed: u64,
    overrides: TimingOverrides,
    name: &str,
    melody_override: Option<&[Option<i16>]>,
    rows: (RowChoice, RowChoice),
    entries: Vec<usize>,
) -> Result<Pattern, GeneratorError> {
    let mut effective = params.clone();
    effective.layout = layout;
    let tones = lane_tones(library, effective.melo_tone, effective.sub_tone)?;
    let mut engine = Engine::new(
        effective.clone(),
        library,
        specs.to_vec(),
        PATTERN_STEPS,
        seed,
    )?;
    engine.chord_label = specs
        .first()
        .map_or_else(String::new, |spec| spec.notes.as_string());

    if let Some(melody) = melody_override {
        engine.generate_accompaniment(&[rows])?;
        engine.melody = melody.to_vec();
        engine.sub = vec![Some(-2); PATTERN_STEPS];
        if layout.sub {
            engine.generate_sub_melody()?;
        }
        engine.fill_reverb();
    } else {
        engine.generate_all(&[rows])?;
    }

    let steps = build_steps(
        LaneRows {
            melody: &engine.melody,
            sub: &engine.sub,
            bass: &engine.bass,
            drums: &engine.drums,
            reverb: &engine.reverb,
            offset: 0,
        },
        layout,
        tones,
        effective.bass_quantize,
        overrides,
    )?;

    Ok(Pattern {
        id: 0,
        name: name.to_string(),
        chord_spans: stored_spans(specs),
        layout: Some(layout),
        origin: Some(PatternOrigin {
            seed,
            params: effective,
            bass_row: rows.0,
            drums_row: rows.1,
            entries,
        }),
        steps,
    })
}
