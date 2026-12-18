//! `generate_music` at song scale: run the whole timeline, copy repeat bars, split.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::model::chord::ChordSpan;
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::library::Library;
use crate::model::song::{
    BARS_MAX, BARS_MIN, GeneratorParams, Pattern, PatternOrigin, RowChoice, SongGenerator,
};

use super::accompaniment::song_row_choices;
use crate::model::step::Step;

use super::chords::mask_from_digits;
use super::engine::Engine;
use super::spans::song_span_specs;
use super::steps::{LaneRows, LaneTones, TimingOverrides, build_steps, lane_tones};
use super::{GeneratorError, ORIGIN_SEED_STEP, Timing};

/// Patterns plus the id-reference arrangement a Generate song produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedSong {
    /// One definition per distinct bar, ids assigned from 0.
    pub patterns: Vec<Pattern>,
    /// One slot per bar, in order.
    pub arrangement: Vec<PatternId>,
    /// The committed timing values the UI writes to the song defaults.
    pub timing: Timing,
}

impl GeneratedSong {
    /// The pattern with `id`, if present.
    pub fn pattern(&self, id: PatternId) -> Option<&Pattern> {
        self.patterns.iter().find(|pattern| pattern.id == id)
    }
}

/// Generate a whole song: N bars of melody, bass, optional sub/drums/reverb, then split
/// into shared 16-step patterns.
pub fn generate_song(
    generator: &SongGenerator,
    library: &Library,
) -> Result<GeneratedSong, GeneratorError> {
    if !(BARS_MIN..=BARS_MAX).contains(&generator.bars) {
        return Err(GeneratorError::Bars(generator.bars));
    }
    if library.tones.is_empty() {
        return Err(GeneratorError::NoTone);
    }
    let progression = library
        .chord(generator.chord)
        .ok_or(GeneratorError::NoChord(generator.chord))?;
    let params = GeneratorParams::from(generator);
    params.layout.validate()?;
    let total_len = usize::from(generator.bars) * 16;
    let specs = song_span_specs(progression, total_len)?;
    let tones = lane_tones(library, params.melo_tone, params.sub_tone)?;

    let mut engine = Engine::new(params.clone(), library, specs, total_len, generator.seed)?;
    engine.chord_label = progression.name.clone();
    let row_choices = song_row_choices(
        params.bass_final_bar,
        params.drums_final_bar,
        usize::from(generator.bars),
    );
    engine.generate_all(&row_choices)?;

    let (patterns, arrangement) = split(&mut engine, &params, generator.seed, tones)?;
    Ok(GeneratedSong {
        patterns,
        arrangement,
        timing: Timing::from(generator),
    })
}

/// One bar's resolved content, used for identical-bar sharing and pattern creation.
///
/// The row choices are part of the comparison: identical steps produced by different
/// rows stay separate patterns, so later regeneration cannot silently change a bar
/// that merely looks the same.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BarData {
    steps: Vec<Step>,
    spans: Vec<ChordSpan>,
    layout: Layout,
    bass_row: RowChoice,
    drums_row: RowChoice,
}

pub(crate) fn split(
    engine: &mut Engine<'_>,
    params: &GeneratorParams,
    song_seed: u64,
    tones: LaneTones,
) -> Result<(Vec<Pattern>, Vec<PatternId>), GeneratorError> {
    let bars = engine.bars();
    let bar_source = engine.bar_sources();
    engine.copy_repeat_bars(&bar_source);

    // A repeat bar reuses its source bar's pattern, so its bar data carries the
    // source bar's choices rather than the row its own bar number would choose.
    let mut effective_rows: Vec<(RowChoice, RowChoice)> = Vec::with_capacity(bars);
    for (source, raw) in bar_source
        .iter()
        .take(bars)
        .zip(engine.row_choices.iter().copied())
    {
        effective_rows.push(match source {
            Some(source) => effective_rows[*source],
            None => raw,
        });
    }

    let mut data = Vec::with_capacity(bars);
    let layout = engine.layout;
    for (bar, &(bass_row, drums_row)) in effective_rows.iter().enumerate().take(bars) {
        let offset = bar * 16;
        let steps = build_steps(
            LaneRows {
                melody: &engine.melody,
                sub: &engine.sub,
                bass: &engine.bass,
                drums: &engine.drums,
                reverb: &engine.reverb,
                offset,
            },
            layout,
            tones,
            params.bass_quantize,
            TimingOverrides::default(),
        )?;
        data.push(BarData {
            steps,
            spans: engine.bar_spans(bar),
            layout,
            bass_row,
            drums_row,
        });
    }

    // Provenance stays apart from `BarData`: entries differing between bars
    // must not stop identical content from sharing, and a pattern created
    // here keeps only its creating bar's entries — repeat and shared bars
    // `continue` below without ever touching the stored list.
    let bar_entries: Vec<Vec<usize>> = (0..bars).map(|bar| engine.bar_entries(bar)).collect();

    let mut patterns: Vec<Pattern> = Vec::new();
    let mut arrangement: Vec<PatternId> = Vec::with_capacity(bars);
    let mut bar_ids: Vec<Option<PatternId>> = vec![None; bars];
    // Fingerprints narrow the identical-bar search; the equality check below
    // still decides a match, and candidates are checked in ascending bar order
    // so the first matching twin wins as before.
    let mut fingerprints: HashMap<u64, Vec<usize>> = HashMap::with_capacity(bars);
    for bar in 0..bars {
        let fingerprint = params.share_identical.then(|| {
            let mut hasher = DefaultHasher::new();
            data[bar].hash(&mut hasher);
            hasher.finish()
        });
        let previous = fingerprint.and_then(|fingerprint| {
            if bar_source[bar].is_some() {
                return None;
            }
            fingerprints
                .get(&fingerprint)
                .into_iter()
                .flatten()
                .copied()
                .find(|&previous| data[previous] == data[bar])
        });
        if let Some(fingerprint) = fingerprint {
            fingerprints.entry(fingerprint).or_default().push(bar);
        }
        if let Some(source) = bar_source[bar] {
            let id = bar_ids[source].expect("a repeat bar's source precedes it");
            arrangement.push(id);
            bar_ids[bar] = Some(id);
            continue;
        }
        if let Some(previous) = previous {
            let id = bar_ids[previous].expect("a shared bar's twin precedes it");
            arrangement.push(id);
            bar_ids[bar] = Some(id);
            continue;
        }
        let id = patterns.len() as PatternId;
        let origin = PatternOrigin {
            seed: song_seed ^ (bar as u64).wrapping_mul(ORIGIN_SEED_STEP),
            params: params.clone(),
            bass_row: data[bar].bass_row,
            drums_row: data[bar].drums_row,
            entries: bar_entries[bar].clone(),
        };
        patterns.push(Pattern {
            id,
            name: format!("Pattern {}", patterns.len() + 1),
            chord_spans: data[bar].spans.clone(),
            layout: None,
            origin: Some(origin),
            steps: data[bar].steps.clone(),
        });
        arrangement.push(id);
        bar_ids[bar] = Some(id);
    }
    Ok((patterns, arrangement))
}

impl Engine<'_> {
    /// Map every bar of a repeated span to the corresponding bar of its source span.
    fn bar_sources(&self) -> Vec<Option<usize>> {
        let mut bar_source = vec![None; self.bars()];
        for (start, source_start, length) in self.repeat_span_copies() {
            let mut offset = 0usize;
            while offset < length {
                let bar = (start + offset) / 16;
                let source_bar = (source_start + offset) / 16;
                if bar < bar_source.len() && source_bar < bar_source.len() {
                    bar_source[bar] = Some(source_bar);
                }
                offset += 16;
            }
        }
        bar_source
    }

    /// Copy every active lane of a repeat bar from its source before splitting.
    fn copy_repeat_bars(&mut self, bar_source: &[Option<usize>]) {
        let layout = self.layout;
        let total = self.total_len;
        for (bar, source) in bar_source.iter().enumerate() {
            let Some(source) = *source else {
                continue;
            };
            let from = source * 16;
            let to = bar * 16;
            if to + 16 > total || from + 16 > total {
                continue;
            }
            self.melody.copy_within(from..from + 16, to);
            self.bass.copy_within(from..from + 16, to);
            if layout.sub {
                self.sub.copy_within(from..from + 16, to);
            }
            if layout.drums {
                self.drums.copy_within(from..from + 16, to);
            }
            if layout.reverb {
                self.reverb.copy_within(from..from + 16, to);
            }
        }
    }

    /// The distinct progression entries whose spans overlap `bar`, ascending.
    ///
    /// A span counts for a bar when its interval intersects the bar, so a bar
    /// spanning an entry change lists both entries.
    fn bar_entries(&self, bar: usize) -> Vec<usize> {
        let bar_start = bar * 16;
        let bar_end = bar_start + 16;
        let mut entries = Vec::new();
        for (index, spec) in self.specs.iter().enumerate() {
            // `specs` and `chord_lists` are parallel (one list per spec), so
            // `span_end` gives this spec's interval end.
            let span_end = self.span_end(index);
            if spec.loc >= bar_end || span_end <= bar_start {
                continue;
            }
            if let Some(entry_index) = spec.entry_index {
                entries.push(entry_index);
            }
        }
        entries.sort_unstable();
        entries.dedup();
        entries
    }

    /// The bar's chord contexts: `loc 0` first, then every mid-bar change with a resolved mask.
    fn bar_spans(&self, bar: usize) -> Vec<ChordSpan> {
        let bar_start = bar * 16;
        let bar_end = bar_start + 16;
        let mut spans = Vec::new();
        for (idx, chord_list) in self.chord_lists.iter().enumerate() {
            let span_start = chord_list.loc;
            let span_end = self.span_end(idx);
            if span_start >= bar_end || span_end <= bar_start {
                continue;
            }
            let loc = span_start.saturating_sub(bar_start);
            let digits = self.resolved_origin(idx);
            spans.push(ChordSpan {
                loc: loc as u8,
                notes: mask_from_digits(&digits),
                base: chord_list.base_override,
            });
        }
        spans
    }
}
