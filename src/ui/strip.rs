//! The shell-owned piano strip: fixed five-octave geometry, input band, note-range
//! bars, playback markers, the song name and drum abbreviations. Geometry is pure:
//! notes map to fixed cells on the key band and [`StripLayout::hit`] resolves a cell
//! to a note or an octave arrow; rendering only paints that layout.

use std::ops::RangeInclusive;

use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::model::instrument::Instrument;
use crate::model::step::Lane;

mod draw;

pub use draw::draw;

/// Cells a white key occupies.
pub const WHITE_KEY_CELLS: u16 = 2;
/// White keys on the fixed keyboard.
pub const WHITE_KEYS: u8 = 35;
/// Width of the key band in cells.
pub const KEY_BAND_WIDTH: u16 = WHITE_KEYS as u16 * WHITE_KEY_CELLS;
/// Cells each octave arrow occupies.
pub const ARROW_CELLS: u16 = 2;
/// Full strip width: both arrows plus the key band.
pub const STRIP_WIDTH: u16 = KEY_BAND_WIDTH + 2 * ARROW_CELLS;
/// Highest input octave index.
pub const INPUT_OCTAVE_MAX: u8 = 4;
/// Written Pyxel pitch of the strip's lowest displayed key (C0).
pub const STRIP_WRITTEN_LOWEST_PITCH: u8 = 12;
/// Written Pyxel pitch of the strip's highest displayed key (B4).
pub const STRIP_WRITTEN_HIGHEST_PITCH: u8 = 71;
/// The ported accompaniment constant the bass bar is derived from.
pub const BASE_HIGHEST_NOTE: u8 = 26;
/// Semitones a range bar spans from its low note.
pub const MELODY_BAR_SPAN: u8 = 16;
/// Notes the fixed keyboard covers.
pub const KEYBOARD_NOTES: u8 = 60;
/// Width at which white `C` keys also carry their octave number.
pub const OCTAVE_LABEL_WIDTH: u16 = 160;

const WHITE_PITCH_CLASSES: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const WHITE_LABELS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
/// Black keys as `(pitch class, pitch class of the white key they sit on)`.
const SHARP_KEYS: [(u8, u8); 5] = [(1, 0), (3, 2), (6, 5), (8, 7), (10, 9)];
const LANE_COLORS: [(Lane, Color); 4] = [
    (Lane::Melody, Color::Yellow),
    (Lane::Bass, Color::Cyan),
    (Lane::Sub, Color::Magenta),
    (Lane::Reverb, Color::Green),
];

/// A key cell inside the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyRect {
    pub note: u8,
    pub x: u16,
    pub width: u16,
    pub sharp: bool,
}

/// What the step being heard says about one lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepNote {
    Pitch(u8),
    Rest,
    Hold,
    Drum(u8),
}

/// The playback module's current-step view. Ticket 08 fills `lanes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepView {
    pub slot: usize,
    pub step: usize,
    pub lanes: Vec<(Lane, StepNote)>,
}

/// One marker cell per pitched lane, carried across frames.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkerCells {
    cells: [Option<u8>; 4],
}

impl MarkerCells {
    /// The marker lane order: the pitched lanes only, drums have no pitch.
    const LANES: [Lane; 4] = [Lane::Melody, Lane::Bass, Lane::Sub, Lane::Reverb];

    fn index(lane: Lane) -> Option<usize> {
        Self::LANES.iter().position(|candidate| *candidate == lane)
    }

    /// Apply the step view: a pitch sets the lane's cell, a hold keeps it and a rest
    /// clears it. `None` leaves every cell untouched and draws no marker.
    pub fn update(&mut self, step: Option<&StepView>) {
        let Some(step) = step else {
            return;
        };
        for (lane, note) in &step.lanes {
            let Some(index) = Self::index(*lane) else {
                continue;
            };
            match note {
                StepNote::Pitch(note) => self.cells[index] = Some(*note),
                StepNote::Rest => self.cells[index] = None,
                StepNote::Hold | StepNote::Drum(_) => {}
            }
        }
    }

    /// Forget every marker; new/open and regenerating do this.
    pub fn clear(&mut self) {
        self.cells = [None; 4];
    }

    /// The marker cells that have a note, in lane order.
    pub fn encodings(&self) -> Vec<(Lane, u8)> {
        let mut markers = Vec::new();
        for (index, lane) in Self::LANES.iter().enumerate() {
            if let Some(note) = self.cells[index] {
                markers.push((*lane, note));
            }
        }
        markers
    }
}

/// One drum label on the bar row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumLabel {
    pub key: u8,
    pub x: u16,
    pub text: String,
    /// The current step's drums key, drawn highlighted.
    pub highlighted: bool,
}

/// The right-aligned song name on the sharp row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongName {
    pub x: u16,
    pub text: String,
}

/// Everything the strip reads for one frame.
pub struct StripInput<'a> {
    /// The whole frame area; the strip spans its width.
    pub area: Rect,
    pub input_octave: u8,
    pub song_name: &'a str,
    /// The open song's `generator.melo_lowest_note`.
    pub melody_low: Option<u8>,
    /// The first built-in preset's `melo_lowest_note`, used only with no song open.
    pub preset_low: Option<u8>,
    pub instruments: &'a [Instrument],
    pub step: Option<&'a StepView>,
    /// The tracker cursor's lane and note; ticket 08 supplies it.
    pub cursor: Option<(Lane, Option<u8>)>,
    /// While SFX mode is active, its full-range entry octave `O-1..O9`.
    pub sfx_octave: Option<i8>,
}

/// A resolved strip: key rects, band, bars, labels and markers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripLayout {
    pub area: Rect,
    pub input_octave: u8,
    /// SFX mode's entry octave when active, else `None`.
    pub sfx_octave: Option<i8>,
    pub band: RangeInclusive<u8>,
    pub keys: Vec<KeyRect>,
    pub melody_bar: Option<RangeInclusive<u8>>,
    pub bass_bar: RangeInclusive<u8>,
    pub song_name: Option<SongName>,
    pub drum_labels: Vec<DrumLabel>,
    pub markers: Vec<(Lane, u8)>,
    pub echo: Option<(Lane, u8)>,
}

/// The result of clicking one strip cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripHit {
    Note(u8),
    OctaveDown,
    OctaveUp,
    None,
}

impl StripLayout {
    /// Whether `delta` can be applied to the active input octave.
    pub fn can_shift(&self, delta: i8) -> bool {
        match self.sfx_octave {
            Some(octave) => {
                let target = i16::from(octave) + i16::from(delta);
                (i16::from(crate::sfx::MIN_OCTAVE)..=i16::from(crate::sfx::MAX_OCTAVE))
                    .contains(&target)
            }
            None => {
                let target = i16::from(self.input_octave) + i16::from(delta);
                (0..=i16::from(INPUT_OCTAVE_MAX)).contains(&target)
            }
        }
    }

    /// Resolve an absolute cell on a key row (or the bar row for the arrows only).
    pub fn hit(&self, x: u16, key_row: bool) -> StripHit {
        let left = self.area.x;
        let right = self.area.x + STRIP_WIDTH;
        if x >= left && x < left + ARROW_CELLS {
            return StripHit::OctaveDown;
        }
        if x >= right.saturating_sub(ARROW_CELLS) && x < right {
            return StripHit::OctaveUp;
        }
        if !key_row {
            return StripHit::None;
        }
        let Some(cell) = x.checked_sub(left + ARROW_CELLS) else {
            return StripHit::None;
        };
        if cell >= KEY_BAND_WIDTH {
            return StripHit::None;
        }
        key_at(cell).map_or(StripHit::None, StripHit::Note)
    }
}

/// Build one frame's strip, updating the marker map from `step`.
pub fn layout(input: StripInput<'_>, previous: &mut MarkerCells) -> StripLayout {
    previous.update(input.step);
    let band_origin = input.area.x + ARROW_CELLS;
    let mut keys = Vec::with_capacity(KEYBOARD_NOTES as usize);
    keys.extend((0..KEYBOARD_NOTES).filter_map(|note| key_rect(note, band_origin)));
    let low = input.melody_low.or(input.preset_low);
    let melody_bar = low.map(|low| note_range(low, MELODY_BAR_SPAN));
    let bass_bar = note_range(BASE_HIGHEST_NOTE.saturating_sub(23), 23);
    let drum_highlight = input.step.and_then(|step| {
        step.lanes.iter().find_map(|(lane, note)| match note {
            StepNote::Drum(key) if *lane == Lane::Drums => Some(*key),
            _ => None,
        })
    });
    let song_name = song_name(input.area, input.song_name);
    let drum_labels = drum_labels(input.area, input.instruments, drum_highlight);
    let echo = input.cursor.and_then(|(lane, note)| {
        let note = note?;
        MarkerCells::index(lane).map(|_| (lane, note.min(KEYBOARD_NOTES - 1)))
    });
    let sfx_octave = input.sfx_octave;
    let input_octave = sfx_octave.map_or_else(
        || input.input_octave.min(INPUT_OCTAVE_MAX),
        |octave| octave.clamp(0, INPUT_OCTAVE_MAX as i8) as u8,
    );
    StripLayout {
        area: input.area,
        input_octave,
        sfx_octave,
        band: input_octave * 12..=input_octave * 12 + 11,
        keys,
        melody_bar,
        bass_bar,
        song_name,
        drum_labels,
        markers: if input.step.is_some() {
            previous.encodings()
        } else {
            Vec::new()
        },
        echo,
    }
}

/// The rectangle of `note` inside a key band starting at `origin`.
pub fn key_rect(note: u8, origin: u16) -> Option<KeyRect> {
    if note >= KEYBOARD_NOTES {
        return None;
    }
    let pitch_class = note % 12;
    let octave = u16::from(note / 12);
    if let Some(index) = WHITE_PITCH_CLASSES.iter().position(|pc| *pc == pitch_class) {
        return Some(KeyRect {
            note,
            x: origin + (octave * 7 + index as u16) * WHITE_KEY_CELLS,
            width: WHITE_KEY_CELLS,
            sharp: false,
        });
    }
    let lower = SHARP_KEYS
        .iter()
        .find(|(sharp, _)| *sharp == pitch_class)
        .map(|(_, lower)| *lower)?;
    let index = WHITE_PITCH_CLASSES.iter().position(|pc| *pc == lower)?;
    Some(KeyRect {
        note,
        x: origin + (octave * 7 + index as u16) * WHITE_KEY_CELLS + 1,
        width: 1,
        sharp: true,
    })
}

/// The note drawn at `cell`, a cell index inside the key band. Sharps win the cell where
/// they overlap the white key boundary.
pub fn key_at(cell: u16) -> Option<u8> {
    if cell >= KEY_BAND_WIDTH {
        return None;
    }
    let cells_per_octave = WHITE_PITCH_CLASSES.len() as u16 * WHITE_KEY_CELLS;
    let octave = cell / cells_per_octave;
    let offset = cell % cells_per_octave;
    let white_index = (offset / WHITE_KEY_CELLS) as usize;
    let pitch_class = WHITE_PITCH_CLASSES[white_index];
    let note = if offset % WHITE_KEY_CELLS == 1 {
        SHARP_KEYS
            .iter()
            .find(|(_, lower)| *lower == pitch_class)
            .map_or(pitch_class, |(sharp, _)| *sharp)
    } else {
        pitch_class
    };
    Some(octave as u8 * 12 + note)
}

/// The notes a bar covers, clipped to the keyboard.
pub fn note_range(low: u8, span: u8) -> RangeInclusive<u8> {
    let low = low.min(KEYBOARD_NOTES - 1);
    let high = low.saturating_add(span).min(KEYBOARD_NOTES - 1);
    low..=high
}

fn song_name(area: Rect, name: &str) -> Option<SongName> {
    if name.is_empty() {
        return None;
    }
    let available = area.width.saturating_sub(STRIP_WIDTH);
    if available < 8 {
        return None;
    }
    let char_count = name.chars().count();
    let (text, width) = if char_count > available as usize {
        let mut text: String = name.chars().take(available as usize - 1).collect();
        text.push('…');
        (text, available)
    } else {
        (name.to_owned(), char_count as u16)
    };
    Some(SongName {
        x: area.x + area.width - width,
        text,
    })
}

fn drum_labels(area: Rect, instruments: &[Instrument], highlight: Option<u8>) -> Vec<DrumLabel> {
    let mut x = area.x + STRIP_WIDTH;
    let limit = area.x + area.width;
    let mut labels = Vec::new();
    if instruments
        .windows(2)
        .all(|pair| pair[0].key <= pair[1].key)
    {
        collect_drum_labels(&mut labels, &mut x, limit, instruments.iter(), highlight);
    } else {
        let mut ordered: Vec<&Instrument> = instruments.iter().collect();
        ordered.sort_by_key(|instrument| instrument.key);
        collect_drum_labels(&mut labels, &mut x, limit, ordered, highlight);
    }
    labels
}

fn collect_drum_labels<'a>(
    labels: &mut Vec<DrumLabel>,
    x: &mut u16,
    limit: u16,
    instruments: impl IntoIterator<Item = &'a Instrument>,
    highlight: Option<u8>,
) {
    for instrument in instruments {
        if *x >= limit {
            break;
        }
        let mut text = String::with_capacity(instrument.abbr.len() + 1);
        text.push_str(&instrument.abbr);
        text.push(
            char::from_digit(u32::from(instrument.key), 16)
                .unwrap_or('0')
                .to_ascii_uppercase(),
        );
        let width = text.chars().count() as u16 + 1;
        labels.push(DrumLabel {
            key: instrument.key,
            x: *x,
            text,
            highlighted: highlight == Some(instrument.key),
        });
        *x += width;
    }
}

#[cfg(test)]
mod tests;
