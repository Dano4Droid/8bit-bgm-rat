//! Sub-lane generation: `put_submelody`, harmony search, gap filling and `check_melody`.
//!
//! The source's always-true `abs(subnote > master_note) < 3` duplicate test is kept
//! verbatim; "fixing" it changes every generated sub line.

use super::GeneratorError;
use super::engine::Engine;
use super::melody::NoteSet;
use super::rhythm::get_rhythm_set;

/// The two lanes `copy_repeat_notes` serves.
#[derive(Debug, Clone, Copy)]
pub(crate) enum RepeatLane {
    Melody,
    Sub,
}

impl Engine<'_> {
    /// `put_submelody`, including the source's always-true `abs(bool) < 3` duplicate test.
    pub(crate) fn put_submelody(&mut self, loc: usize, note: i16, note_len: usize) {
        let mut master_note: Option<i16> = None;
        let mut subnote = note;
        let mut master_loc = loc as isize;
        while master_loc >= 0 {
            master_note = self.melody[master_loc as usize];
            if let Some(master) = master_note
                && master >= 0
            {
                let prev_note = if note == -2 { master } else { note };
                subnote = self.search_downer_note(Some(prev_note), master, master_loc as usize);
                break;
            }
            master_loc -= 1;
        }

        let mut prev_subnote: Option<i16> = None;
        for idx in 0..note_len {
            let at = loc + idx;
            if let Some(master) = self.melody[at]
                && master >= 0
            {
                master_note = Some(master);
            }
            // Kept verbatim: `abs(subnote > master_note) < 3` is always true.
            let duplicate = master_note.is_some_and(|master| i16::from(subnote > master).abs() < 3);
            if duplicate && let Some(master) = master_note {
                subnote = self.search_downer_note(Some(subnote), master, at);
            }
            self.sub[at] = if Some(subnote) != prev_subnote {
                Some(subnote)
            } else {
                None
            };
            prev_subnote = Some(subnote);
        }
    }

    /// `search_downer_note`: the harmony below the melody.
    pub(crate) fn search_downer_note(
        &mut self,
        prev_note: Option<i16>,
        master_note: i16,
        loc: usize,
    ) -> i16 {
        if self.layout.sub && master_note >= 0 {
            // The source calls `get_subnotes` before the carried-note test, so its side
            // effect on `chord_notes` happens even when the previous note is returned.
            let notes = self.get_subnotes(loc);
            if let Some(prev) = prev_note
                && (prev - master_note).abs() >= 3
            {
                return prev;
            }
            if let Some(notes) = notes {
                let mut cur_note = master_note - 3;
                while cur_note >= i16::from(self.params.melo_lowest_note) {
                    if notes
                        .iter()
                        .any(|note| note.0 as i16 == cur_note && matches!(note.1, 1..=3))
                    {
                        return cur_note;
                    }
                    cur_note -= 1;
                }
            }
        }
        -1
    }

    /// `generate_sub_melody`: fill quarter-note-aligned gaps over the existing melody.
    pub(crate) fn generate_sub_melody(&mut self) -> Result<(), GeneratorError> {
        let rhythm_sub = get_rhythm_set(self, true, self.params.melo_use16)?;
        let mut prev_note_loc: isize = -1;
        for loc in 0..self.total_len {
            if let Some(note) = self.sub[loc].filter(|note| *note >= 0) {
                prev_note_loc = loc as isize;
                self.prev_note = note;
            } else if loc as isize - prev_note_loc >= 4
                && loc % 4 == 0
                && let NoteSet::Notes(notesets) = self.get_next_notes(&rhythm_sub, loc, true)
            {
                for (note_loc, note, note_len) in notesets {
                    self.put_submelody(note_loc, note, note_len);
                }
                prev_note_loc = loc as isize;
            }
        }
        self.repair_sub_chord_tones();
        self.copy_repeat_notes(RepeatLane::Sub);
        Ok(())
    }

    /// `repair_sub_chord_tones`: best-effort placement of missing required tones.
    pub(crate) fn repair_sub_chord_tones(&mut self) {
        let mut spans = Vec::new();
        for idx in 0..self.chord_lists.len() {
            let span_start = self.chord_lists[idx].loc;
            let span_end = self.span_end(idx);
            spans.push((span_start, span_end, self.chord_lists[idx].notes.clone()));
        }
        for (span_start, span_end, notes) in spans {
            let mut need_notes: Vec<u8> = Vec::new();
            for chord in &notes {
                let note = (chord.0 % 12) as u8;
                if chord.1 == 1 && !need_notes.contains(&note) {
                    need_notes.push(note);
                }
            }
            for loc in span_start..span_end {
                for lane in [&self.melody, &self.sub] {
                    if let Some(note) = lane[loc]
                        && note >= 0
                        && need_notes.contains(&((note % 12) as u8))
                    {
                        let pitch = (note % 12) as u8;
                        need_notes.retain(|value| *value != pitch);
                    }
                }
            }
            for pitch_class in need_notes {
                self.add_sub_note(pitch_class, span_start, span_end);
            }
        }
    }

    /// `add_sub_note`: place one sub note of the given pitch class inside a span.
    pub(crate) fn add_sub_note(&mut self, pitch_class: u8, span_start: usize, span_end: usize) {
        let mut silent_loc = None;
        let mut doubled_loc = None;
        let mut retarget_loc = None;
        for loc in span_start..span_end {
            if loc % 2 != 0 {
                continue;
            }
            let note = self.sub[loc];
            if note.is_some_and(|note| note >= 0) {
                if retarget_loc.is_none() {
                    retarget_loc = Some(loc);
                }
                continue;
            }
            if self.get_melody_note(loc as isize).is_none() {
                if silent_loc.is_none() {
                    silent_loc = Some(loc);
                }
            } else if doubled_loc.is_none() {
                doubled_loc = Some(loc);
            }
        }
        let loc = silent_loc.or(doubled_loc).or(retarget_loc);
        let Some(loc) = loc else {
            return;
        };
        let mut master_note = self.get_melody_note(loc as isize);
        if master_note.is_none() {
            master_note = self.get_next_melody_note(loc as isize, span_end as isize);
        }
        let master_note = master_note.unwrap_or(i16::from(self.params.melo_lowest_note) + 24);
        let Some(note) = self.find_sub_note(pitch_class, master_note) else {
            return;
        };
        self.sub[loc] = Some(note);
        // Sustain until the next sub note or the chord change.
        for idx in 1..4 {
            if loc + idx >= span_end {
                break;
            }
            if self.sub[loc + idx].is_some_and(|note| note >= 0) {
                break;
            }
            self.sub[loc + idx] = None;
        }
    }

    /// `get_melody_note`: the note sounding at `loc`, if any.
    pub(crate) fn get_melody_note(&self, mut loc: isize) -> Option<i16> {
        while loc >= 0 {
            if let Some(note) = self.melody[loc as usize] {
                return if note >= 0 { Some(note) } else { None };
            }
            loc -= 1;
        }
        None
    }

    /// `get_next_melody_note`: the first sounding note from `loc` to `limit`.
    pub(crate) fn get_next_melody_note(&self, loc: isize, limit: isize) -> Option<i16> {
        for next_loc in loc..limit {
            if let Some(note) = self.get_melody_note(next_loc) {
                return Some(note);
            }
        }
        None
    }

    /// `find_sub_note`: a note of the pitch class at least three semitones from the master.
    pub(crate) fn find_sub_note(&self, pitch_class: u8, master_note: i16) -> Option<i16> {
        let lowest = i16::from(self.params.melo_lowest_note);
        let pitch_class = i16::from(pitch_class);
        let mut note = master_note - 3;
        while note >= lowest {
            if note % 12 == pitch_class {
                return Some(note);
            }
            note -= 1;
        }
        let mut note = lowest + (pitch_class - lowest).rem_euclid(12);
        while note < master_note + 12 {
            if (note - master_note).abs() >= 3 {
                return Some(note);
            }
            note += 12;
        }
        None
    }

    /// `check_melody`: required pitch classes per span, fired only on a chord change.
    pub(crate) fn check_melody(&self) -> bool {
        let mut cur_chord_idx: isize = -1;
        let mut need_notes: Vec<u8> = Vec::new();
        for loc in 0..self.total_len {
            let (next_chord_idx, _) = self.chord_at(loc as isize);
            if next_chord_idx as isize > cur_chord_idx {
                if !need_notes.is_empty() {
                    return false;
                }
                cur_chord_idx = next_chord_idx as isize;
                need_notes.clear();
                for chord in &self.chord_lists[next_chord_idx].notes {
                    let note = (chord.0 % 12) as u8;
                    if chord.1 == 1 && !need_notes.contains(&note) {
                        need_notes.push(note);
                    }
                }
            }
            if let Some(note) = self.melody[loc]
                && note >= 0
            {
                let pitch = (note % 12) as u8;
                if need_notes.contains(&pitch) {
                    need_notes.retain(|value| *value != pitch);
                }
            }
            if self.layout.sub
                && let Some(note) = self.sub[loc]
                && note >= 0
            {
                let pitch = (note % 12) as u8;
                if need_notes.contains(&pitch) {
                    need_notes.retain(|value| *value != pitch);
                }
            }
        }
        true
    }

    /// The source `copy_repeat_notes` for one lane.
    pub(crate) fn copy_repeat_notes(&mut self, lane: RepeatLane) {
        for (dest, source_start, length) in self.repeat_span_copies() {
            match lane {
                RepeatLane::Melody => {
                    let source: Vec<Option<i16>> =
                        self.melody[source_start..source_start + length].to_vec();
                    self.melody[dest..dest + length].copy_from_slice(&source);
                }
                RepeatLane::Sub => {
                    let source: Vec<Option<i16>> =
                        self.sub[source_start..source_start + length].to_vec();
                    self.sub[dest..dest + length].copy_from_slice(&source);
                }
            }
        }
    }
}
