//! Shared generation state: the chord list, lane buffers and the RNG stream.

use rand::SeedableRng;
use rand_xoshiro::Xoshiro256StarStar;

use crate::model::library::Library;
use crate::model::song::{GeneratorParams, RowChoice};

use super::GeneratorError;
use super::chords::{ChordList, make_chord_lists};
use super::spans::SpanSpec;

/// Defensive cap for the source's `while True` candidate loops.
pub(crate) const CANDIDATE_GUARD: usize = 10_000;

/// The raw melody arrays use the source's sentinels: `Some(-2)` unset, `Some(-1)` rest,
/// `None` hold, `Some(note)` a pitch. Bass keeps `Some(-1)`/`None`/`Some(note)`.
pub(crate) type LaneValues = Vec<Option<i16>>;

/// Everything one generation run mutates, mirroring the source `App` fields that matter.
pub(crate) struct Engine<'a> {
    pub params: GeneratorParams,
    pub layout: crate::model::layout::Layout,
    pub library: &'a Library,
    pub total_len: usize,
    pub specs: Vec<SpanSpec>,
    pub chord_lists: Vec<ChordList>,
    pub chord_label: String,
    pub melody: LaneValues,
    pub sub: LaneValues,
    pub bass: LaneValues,
    pub drums: Vec<Option<u8>>,
    pub reverb: LaneValues,
    /// The bass and drums row chosen for each bar, indexed by bar; `split` reads these
    /// back as pattern provenance. Defaults to `basic` for every bar.
    pub row_choices: Vec<(RowChoice, RowChoice)>,
    pub rng: Xoshiro256StarStar,
    // Source `cur_chord_idx` starts at -1, hence the signed type.
    pub cur_chord_idx: isize,
    pub cur_chord_loc: isize,
    pub is_repeat: bool,
    pub chord_list: usize,
    pub prev_note: i16,
    pub first_in_chord: bool,
    pub chord_notes: Vec<(u16, u8)>,
}

impl<'a> Engine<'a> {
    pub(crate) fn new(
        params: GeneratorParams,
        library: &'a Library,
        specs: Vec<SpanSpec>,
        total_len: usize,
        seed: u64,
    ) -> Result<Self, GeneratorError> {
        let layout = params.layout;
        layout.validate()?;
        let chord_lists = make_chord_lists(&specs, &params, layout)?;
        Ok(Self {
            params,
            layout,
            library,
            total_len,
            specs,
            chord_lists,
            chord_label: String::new(),
            melody: vec![None; total_len],
            sub: vec![None; total_len],
            bass: vec![None; total_len],
            drums: vec![None; total_len],
            reverb: vec![None; total_len],
            row_choices: vec![(RowChoice::Basic, RowChoice::Basic); total_len.div_ceil(16)],
            rng: Xoshiro256StarStar::seed_from_u64(seed),
            cur_chord_idx: -1,
            cur_chord_loc: -1,
            is_repeat: false,
            chord_list: 0,
            prev_note: -1,
            first_in_chord: true,
            chord_notes: Vec::new(),
        })
    }

    pub(crate) fn bars(&self) -> usize {
        self.total_len / 16
    }

    /// Run the whole source `generate_music` pipeline: backing track, melody, reverb.
    ///
    /// `row_choices` holds one explicit bass/drums row pair per bar, in bar order.
    pub(crate) fn generate_all(
        &mut self,
        row_choices: &[(RowChoice, RowChoice)],
    ) -> Result<(), GeneratorError> {
        self.generate_accompaniment(row_choices)?;
        self.regenerate_melody()?;
        self.fill_reverb();
        Ok(())
    }

    /// The source `set_chord_lists`, rerun after a failed melody validation.
    pub(crate) fn rebuild_chord_lists(&mut self) -> Result<(), GeneratorError> {
        self.chord_lists = make_chord_lists(&self.specs, &self.params, self.layout)?;
        Ok(())
    }

    /// `get_chord`: the span containing `loc` and the next span's location.
    pub(crate) fn chord_at(&self, loc: isize) -> (usize, isize) {
        let mut next_chord_loc = self.total_len as isize;
        let mut idx = 0usize;
        for rev_idx in 0..self.chord_lists.len() {
            let candidate = self.chord_lists.len() - rev_idx - 1;
            if loc >= self.chord_lists[candidate].loc as isize {
                idx = candidate;
                break;
            }
            next_chord_loc = self.chord_lists[candidate].loc as isize;
        }
        (idx, next_chord_loc)
    }

    /// End of the span at `idx` (next span's loc or song end).
    pub(crate) fn span_end(&self, idx: usize) -> usize {
        self.chord_lists
            .get(idx + 1)
            .map_or(self.total_len, |next| next.loc)
    }

    /// Follow a repeat chain to the span that actually carries the mask.
    pub(crate) fn resolved_origin(&self, mut idx: usize) -> [u8; 12] {
        let mut guard = 0usize;
        while let Some(target) = self.chord_lists[idx].repeat {
            idx = target;
            guard += 1;
            if guard > self.chord_lists.len() {
                break;
            }
        }
        self.chord_lists[idx].notes_origin
    }

    /// Every repeat span as `(dest_start, source_start, length)`.
    pub(crate) fn repeat_span_copies(&self) -> Vec<(usize, usize, usize)> {
        let mut copies = Vec::new();
        for (idx, chord_list) in self.chord_lists.iter().enumerate() {
            let Some(source_idx) = chord_list.repeat else {
                continue;
            };
            let start = chord_list.loc;
            let end = self.span_end(idx);
            let source_start = self.chord_lists[source_idx].loc;
            let source_end = self.span_end(source_idx);
            let length = (end - start).min(source_end - source_start);
            if length > 0
                && start + length <= self.total_len
                && source_start + length <= self.total_len
            {
                copies.push((start, source_start, length));
            }
        }
        copies
    }

    /// Reverb is the melody shifted one step forward over the whole timeline.
    pub(crate) fn fill_reverb(&mut self) {
        if self.layout.reverb && !self.layout.sub {
            for loc in 0..self.total_len {
                self.reverb[loc] = self.melody[(loc + self.total_len - 1) % self.total_len];
            }
        }
    }
}
