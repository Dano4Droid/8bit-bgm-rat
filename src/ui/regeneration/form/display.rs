//! Display text for the regeneration form's field rows.

use crate::model::library::Library;
use crate::ui::format::layout_text;
use crate::ui::song::row_label;

use super::{RegenerationForm, Row};

impl RegenerationForm {
    /// The freeze toggle state of a freeze row.
    pub(super) fn freeze_state(&self, row: Row) -> bool {
        match row {
            Row::FreezeMelody => self.freeze_melody,
            Row::FreezeBass => self.freeze_bass,
            Row::FreezeSub => self.freeze_sub,
            Row::FreezeDrums => self.freeze_drums,
            Row::FreezeReverb => self.freeze_reverb,
            Row::FreezeTiming => self.freeze_timing,
            Row::FreezeChannel1 => self.freeze_channel[0],
            Row::FreezeChannel2 => self.freeze_channel[1],
            Row::FreezeChannel3 => self.freeze_channel[2],
            Row::FreezeChannel4 => self.freeze_channel[3],
            _ => false,
        }
    }

    /// The display text of one field row; action rows render empty.
    pub fn value_text(&self, row: Row, library: &Library) -> String {
        match row {
            Row::Seed => {
                if self.seed_blank() {
                    "(blank)".to_owned()
                } else {
                    self.seed_text.clone()
                }
            }
            Row::KeepSeed => {
                if self.seed_blank() {
                    yes(self.keep_seed)
                } else {
                    "(seed set)".to_owned()
                }
            }
            Row::Bass => optional_named(
                self.bass,
                self.bass
                    .and_then(|id| library.bass(id))
                    .map(|entry| entry.name.as_str()),
            ),
            Row::Drums => optional_named(
                self.drums,
                self.drums
                    .and_then(|id| library.drums(id))
                    .map(|entry| entry.name.as_str()),
            ),
            Row::BassQuantize => optional_value(self.bass_quantize),
            Row::MeloTone => optional_named(
                self.melo_tone,
                self.melo_tone
                    .and_then(|id| library.tone(id))
                    .map(|entry| entry.name.as_str()),
            ),
            Row::SubTone => optional_named(
                self.sub_tone,
                self.sub_tone
                    .and_then(|id| library.tone(id))
                    .map(|entry| entry.name.as_str()),
            ),
            Row::LowestNote => optional_value(self.melo_lowest_note),
            Row::Density => optional_value(self.melo_density),
            Row::Use16 => optional_value(self.melo_use16.map(yes)),
            Row::Transpose => self
                .transpose
                .map_or_else(|| "unchanged".to_owned(), |value| format!("{value:+}")),
            Row::Layout => self
                .layout
                .map_or_else(|| "unchanged".to_owned(), layout_text),
            Row::BassRow => optional_value(self.bass_row.map(row_label)),
            Row::DrumsRow => optional_value(self.drums_row.map(row_label)),
            row if row.is_freeze() => {
                if self.freeze_state(row) {
                    "[x]".to_owned()
                } else {
                    "[ ]".to_owned()
                }
            }
            _ => String::new(),
        }
    }
}

fn yes(value: bool) -> String {
    if value { "on" } else { "off" }.to_owned()
}

fn optional_value<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| "unchanged".to_owned(), |value| value.to_string())
}

fn optional_named<T: ToString>(value: Option<T>, name: Option<&str>) -> String {
    match value {
        None => "unchanged".to_owned(),
        Some(id) => format!("{} {}", id.to_string(), name.unwrap_or("-")),
    }
}
