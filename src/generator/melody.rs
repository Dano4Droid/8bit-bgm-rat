//! Melody and sub-lane generation: the source's `generate_melody`/`get_next_notes`
//! control flow, including every draw site and its guards.

use rand::RngExt;

use super::GeneratorError;
use super::engine::{CANDIDATE_GUARD, Engine};
use super::rhythm::get_rhythm_set;
use super::sub::RepeatLane;

/// The source's melody retry cap.
const MELODY_ATTEMPTS: usize = 10_000;

/// What `get_next_notes` produced for one location.
pub(crate) enum NoteSet {
    /// One or more `(loc, note, length)` placements.
    Notes(Vec<(usize, i16, usize)>),
    /// The span repeats an earlier bar; the caller copies the source note.
    Repeat,
    /// No placement (empty sub candidates, or the redraw artifact's unusable entry).
    None,
}

impl Engine<'_> {
    /// `regenerate_melody`: retry the whole melody until `check_melody` passes.
    pub(crate) fn regenerate_melody(&mut self) -> Result<(), GeneratorError> {
        self.regenerate_melody_within(MELODY_ATTEMPTS)
    }

    /// `regenerate_melody` with an explicit retry cap (the test seam for the no-hang
    /// guarantee; production always uses [`MELODY_ATTEMPTS`]).
    pub(crate) fn regenerate_melody_within(
        &mut self,
        attempts: usize,
    ) -> Result<(), GeneratorError> {
        for _ in 0..attempts {
            self.generate_melody()?;
            if self.check_melody() {
                return Ok(());
            }
            self.rebuild_chord_lists()?;
        }
        Err(GeneratorError::NoValidMelody(attempts))
    }

    /// `generate_melody`: one pass over the whole timeline.
    pub(crate) fn generate_melody(&mut self) -> Result<(), GeneratorError> {
        self.melody = vec![Some(-2); self.total_len];
        self.sub = vec![Some(-2); self.total_len];
        let use16 = self.params.melo_use16;

        let mut rhythm_main_list = Vec::with_capacity(5);
        for _ in 0..5 {
            rhythm_main_list.push(get_rhythm_set(self, false, use16)?);
        }
        rhythm_main_list.sort_by_key(Vec::len);
        let density = usize::from(self.params.melo_density).min(rhythm_main_list.len() - 1);
        let rhythm_main = rhythm_main_list[density].clone();

        for loc in 0..self.total_len {
            if self.melody[loc] != Some(-2) {
                continue;
            }
            match self.get_next_notes(&rhythm_main, loc, false) {
                NoteSet::Repeat => {
                    // Bar-level repeat: copy the note from the source span.
                    let repeat = self.chord_lists[self.chord_list]
                        .repeat
                        .expect("repeat branch implies a repeat span");
                    let repeat_loc = self.chord_lists[repeat].loc as isize;
                    let target = repeat_loc + loc as isize - self.cur_chord_loc;
                    let note = self
                        .melody
                        .get(target as usize)
                        .copied()
                        .unwrap_or(Some(-2));
                    self.put_melody(loc, note, 1);
                }
                NoteSet::Notes(notesets) => {
                    let mut notesets_len = 0usize;
                    for (note_loc, note, note_len) in notesets {
                        if note_len == 0 {
                            continue;
                        }
                        self.put_melody(note_loc, Some(note), note_len);
                        notesets_len += note_len;
                    }
                    self.put_submelody(loc, -2, notesets_len);
                }
                NoteSet::None => {}
            }
        }
        self.copy_repeat_notes(RepeatLane::Melody);
        if self.layout.sub {
            self.generate_sub_melody()?;
        }
        Ok(())
    }

    /// `get_next_notes`. `None` means the span repeats an earlier bar; `Some(empty)` is
    /// the source's anticipatory repeat case.
    pub(crate) fn get_next_notes(
        &mut self,
        rhythm_set: &[(usize, i32)],
        loc: usize,
        is_sub: bool,
    ) -> NoteSet {
        let mut pat_idx = 0usize;
        let mut pat: Option<i32> = None;
        for (index, rhythm) in rhythm_set.iter().enumerate() {
            if loc == rhythm.0 {
                pat = Some(rhythm.1);
                pat_idx = index;
                break;
            } else if loc < rhythm.0 {
                pat_idx = index;
                break;
            }
        }
        let Some(next) = rhythm_set.get(pat_idx + 1) else {
            return NoteSet::None;
        };
        let note_len = next.0 as isize - loc as isize;
        // A `use16` redraw appends another batch at the same locs, so the source's flat
        // list can run backwards here. The source's negative-length write is a no-op;
        // reproducing that instead of indexing with a wrapped length.
        if note_len <= 0 {
            return NoteSet::Notes(Vec::new());
        }

        let mut change_code = false;
        let mut premonitory = false;
        let (mut next_chord_idx, mut next_chord_loc) = self.chord_at(loc as isize);
        if next_chord_idx as isize > self.cur_chord_idx {
            change_code = true;
        } else if !self.is_repeat && loc as isize + note_len > next_chord_loc {
            (next_chord_idx, next_chord_loc) = self.chord_at(loc as isize + note_len);
            change_code = true;
            premonitory = true;
        }
        if change_code {
            self.chord_list = next_chord_idx;
            self.cur_chord_idx = next_chord_idx as isize;
            self.cur_chord_loc = loc as isize;
            self.first_in_chord = true;
            self.is_repeat = self.chord_lists[next_chord_idx].repeat.is_some();
        }
        if self.is_repeat {
            return if premonitory {
                NoteSet::Notes(Vec::new())
            } else {
                NoteSet::Repeat
            };
        }
        if pat == Some(-1) {
            return NoteSet::Notes(vec![(loc, -1, note_len as usize)]);
        }

        self.chord_notes = self.chord_lists[self.chord_list].notes.clone();
        let Some(next_idx) = self.get_target_note(is_sub, Some(loc)) else {
            return NoteSet::None;
        };

        // How many consecutive notes fit (same chord and a quarter note or shorter).
        let mut following: Vec<(usize, usize)> = Vec::new();
        let mut prev_loc = loc;
        let mut step_index = 0usize;
        while let Some(next) = rhythm_set.get(pat_idx + 1 + step_index) {
            let pat_loc = next.0 as isize;
            if pat_loc < prev_loc as isize {
                // Same redraw artifact as above: no usable next onset in this pass.
                break;
            }
            let no_next = pat_loc >= next_chord_loc || pat_loc - prev_loc as isize > 4;
            if following.is_empty() || !no_next {
                following.push((prev_loc, (pat_loc - prev_loc as isize) as usize));
            }
            if no_next {
                break;
            }
            prev_loc = pat_loc as usize;
            step_index += 1;
        }
        let Some(&(loc, note_len)) = following.first() else {
            return NoteSet::None;
        };

        let mut cur_idx = None;
        if !premonitory {
            for (idx, note) in self.chord_notes.iter().enumerate() {
                if self.prev_note == note.0 as i16 {
                    cur_idx = Some(idx);
                    break;
                }
            }
        }
        // First note after a rest or outside the chord tones.
        if self.prev_note < 0 || cur_idx.is_none() {
            let note = self.chord_notes[next_idx].0 as i16;
            return NoteSet::Notes(vec![(loc, note, note_len)]);
        }
        let Some(cur_idx) = cur_idx else {
            return NoteSet::None;
        };
        let mut next_idx = next_idx;
        let diff = (next_idx as isize - cur_idx as isize).unsigned_abs();
        let mut direction: isize = if next_idx > cur_idx { 1 } else { -1 };

        // Neighbor tone / repeated note.
        if diff == 0 {
            let cnt = following.len() / 2;
            // The draw happens whenever cnt is non-zero, before the `not is_sub` test.
            let neighbor = if cnt != 0 {
                self.rng.random_range(0..=1usize) != 0
            } else {
                false
            };
            if cnt != 0 && neighbor && !is_sub {
                let mut results = Vec::new();
                for i in 0..cnt {
                    let mut attempts = 0usize;
                    while next_idx == cur_idx {
                        attempts += 1;
                        if attempts > CANDIDATE_GUARD {
                            // Every candidate is the current note: keep it rather than
                            // reproducing the source's unbounded retry.
                            return NoteSet::Notes(vec![(loc, self.prev_note, note_len)]);
                        }
                        let Some(target) = self.get_target_note(false, None) else {
                            return NoteSet::None;
                        };
                        next_idx = target;
                    }
                    direction = if next_idx > cur_idx { 1 } else { -1 };
                    let note = self.chord_notes[(cur_idx as isize + direction) as usize].0 as i16;
                    let prev_note = self.prev_note;
                    let note_follow = following[i * 2];
                    results.push((note_follow.0, note, note_follow.1));
                    let note_follow = following[i * 2 + 1];
                    results.push((note_follow.0, prev_note, note_follow.1));
                }
                return NoteSet::Notes(results);
            }
            return NoteSet::Notes(vec![(loc, self.prev_note, note_len)]);
        }
        // Not enough length for a step / large leap.
        if diff > following.len() {
            let note = self.chord_notes[next_idx].0 as i16;
            return NoteSet::Notes(vec![(loc, note, note_len)]);
        }
        // Step.
        let mut results = Vec::new();
        let mut i = 0usize;
        while next_idx != cur_idx {
            let stepped = cur_idx as isize + direction;
            if stepped < 0 {
                break;
            }
            let stepped = stepped as usize;
            if stepped >= self.chord_notes.len() || i >= following.len() {
                break;
            }
            let note = self.chord_notes[stepped].0 as i16;
            let note_follow = following[i];
            results.push((note_follow.0, note, note_follow.1));
            i += 1;
            next_idx = stepped;
        }
        NoteSet::Notes(results)
    }

    /// `get_target_note`. `None` means the candidate list is empty, so no draw happens.
    pub(crate) fn get_target_note(&mut self, is_sub: bool, loc: Option<usize>) -> Option<usize> {
        let chord_list = &self.chord_lists[self.chord_list];
        let no_root = self.first_in_chord || chord_list.no_root;
        let allowed: &[u8] = if no_root { &[1, 3] } else { &[1, 2, 3] };
        let notes = if is_sub {
            let notes = self.get_subnotes(loc?)?;
            self.chord_notes = notes.clone();
            notes
        } else {
            self.chord_notes.clone()
        };
        if notes.is_empty() {
            return None;
        }

        // If every leap candidate is more than an octave away, choose the lowest note.
        let mut highest_note = 0i16;
        let mut highest_idx = 0usize;
        for (idx, noteset) in notes.iter().enumerate() {
            if noteset.0 as i16 > highest_note && allowed.contains(&noteset.1) {
                highest_note = noteset.0 as i16;
                highest_idx = idx;
            }
        }
        if self.prev_note - highest_note > 12 {
            return Some(highest_idx);
        }

        for _ in 0..CANDIDATE_GUARD {
            let idx = self.rng.random_range(0..notes.len());
            if !allowed.contains(&notes[idx].1) {
                continue;
            }
            let note = notes[idx].0 as i16;
            if self.prev_note >= 0 {
                let diff = (self.prev_note - note).abs();
                if diff > 12 {
                    continue;
                }
                // Octave leaps are discounted; the draw happens before the sub test.
                let factor = if diff != 12 { diff } else { diff - 6 };
                let roll = self.rng.random_range(0..=15usize) as i16;
                if roll < factor && !is_sub {
                    continue;
                }
            }
            return Some(idx);
        }
        None
    }

    /// `get_subnotes`: the harmony candidates between the bass and the melody.
    pub(crate) fn get_subnotes(&mut self, start_loc: usize) -> Option<Vec<(u16, u8)>> {
        let mut master_note: Option<i16> = None;
        let mut base_note: Option<i16> = None;
        let mut loc = start_loc;
        let mut scanned = 0usize;
        while (master_note.is_none() || base_note.is_none()) && scanned < self.total_len {
            if master_note.is_none() && self.melody[loc] != Some(-1) {
                master_note = self.melody[loc];
            }
            if base_note.is_none() && self.bass[loc] != Some(-1) {
                base_note = self.bass[loc];
            }
            loc = (loc + self.total_len - 1) % self.total_len;
            scanned += 1;
        }
        let (Some(master_note), Some(base_note)) = (master_note, base_note) else {
            // No master melody and bass note in the whole timeline: skip the placement.
            return None;
        };
        let notes_origin = self.chord_lists[self.chord_list].notes_origin;
        let mut results = Vec::new();
        let mut has_important_tone = false;
        let mut idx = 0usize;
        loop {
            let note_type = notes_origin[idx % 12];
            if matches!(note_type, 1 | 2 | 3 | 9) {
                let note = 12 + idx as i16 + i16::from(self.params.transpose);
                // Allow from bass + 3 to melody - 3.
                if note > master_note - 3 && has_important_tone {
                    break;
                }
                if note >= base_note + 3 {
                    results.push((note as u16, note_type));
                    if matches!(note_type, 1 | 3) {
                        has_important_tone = true;
                    }
                }
            }
            idx += 1;
            if idx >= CANDIDATE_GUARD || (results.is_empty() && idx >= 12 * 12) {
                break;
            }
        }
        self.chord_notes = results.clone();
        if results.is_empty() {
            return None;
        }
        Some(results)
    }

    /// `put_melody`. `None` is a hold copied from a repeat source.
    pub(crate) fn put_melody(&mut self, loc: usize, note: Option<i16>, note_len: usize) {
        for idx in 0..note_len {
            self.melody[loc + idx] = if idx == 0 { note } else { None };
        }
        if let Some(note) = note {
            self.prev_note = note;
            self.first_in_chord = false;
        }
    }
}
