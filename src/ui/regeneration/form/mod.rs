//! The regeneration overlay's form: every request field, its display text,
//! freeze selection and the mapping into the shared operation request. Every
//! override starts at its `unchanged` sentinel and only explicitly set fields
//! are sent; the seed/keep-seed pair never conflicts.

mod cycle;
mod display;
mod rows;

pub(crate) use rows::{RegenerationTarget, Row};

use crate::generator::FreezeToken;
use crate::model::ids::{BassId, DrumId, ToneId};
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::model::step::Lane;
use crate::ui::operations::RegenOverrides;

/// The seed digit buffer would exceed the unsigned 64-bit maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SeedOverflow;

impl std::fmt::Display for SeedOverflow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("seed overflows the unsigned 64-bit maximum")
    }
}

/// The overlay's editable values, always starting fresh at the unchanged
/// defaults for every Song-tab overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RegenerationForm {
    /// Decimal digits typed on the seed row; empty means no explicit seed.
    pub seed_text: String,
    pub keep_seed: bool,
    pub bass: Option<BassId>,
    pub drums: Option<DrumId>,
    pub bass_quantize: Option<u8>,
    pub melo_tone: Option<ToneId>,
    pub sub_tone: Option<ToneId>,
    pub melo_lowest_note: Option<u8>,
    pub melo_density: Option<u8>,
    pub melo_use16: Option<bool>,
    pub transpose: Option<i8>,
    pub layout: Option<Layout>,
    pub bass_row: Option<RowChoice>,
    pub drums_row: Option<RowChoice>,
    pub freeze_melody: bool,
    pub freeze_bass: bool,
    pub freeze_sub: bool,
    pub freeze_drums: bool,
    pub freeze_reverb: bool,
    pub freeze_timing: bool,
    pub freeze_channel: [bool; 4],
}

impl RegenerationForm {
    /// The explicit seed parsed from the digit buffer, `None` while blank.
    pub fn explicit_seed(&self) -> Option<u64> {
        if self.seed_text.is_empty() {
            None
        } else {
            self.seed_text.parse::<u64>().ok()
        }
    }

    /// Whether the seed row is blank; keep-seed is active only then.
    pub fn seed_blank(&self) -> bool {
        self.seed_text.is_empty()
    }

    /// The request's seed/keep-seed pair: an explicit seed disables keep-seed,
    /// and a blank seed sends the toggle. Never emits `seed: Some` with
    /// `keep_seed: true`.
    pub fn seed_request(&self) -> (Option<u64>, bool) {
        match self.explicit_seed() {
            Some(value) => (Some(value), false),
            None => (None, self.keep_seed),
        }
    }

    /// Append one decimal digit to the seed; `Err` on u64 overflow, leaving
    /// the previous value untouched.
    pub fn append_seed_digit(&mut self, digit: u8) -> Result<(), SeedOverflow> {
        let mut candidate = self.seed_text.clone();
        candidate.push(char::from(b'0' + digit));
        if candidate.parse::<u64>().is_ok() {
            self.seed_text = candidate;
            Ok(())
        } else {
            Err(SeedOverflow)
        }
    }

    /// Remove the seed's last digit, becoming blank when empty.
    pub fn backspace_seed(&mut self) {
        self.seed_text.pop();
    }

    /// Clear the seed back to blank.
    pub fn clear_seed(&mut self) {
        self.seed_text.clear();
    }

    /// The shared overrides object carrying only explicitly set fields; `None`
    /// when every override is still `unchanged`.
    pub fn overrides(&self) -> Option<RegenOverrides> {
        let overrides = RegenOverrides {
            bass: self.bass,
            drums: self.drums,
            bass_quantize: self.bass_quantize,
            melo_tone: self.melo_tone,
            sub_tone: self.sub_tone,
            melo_lowest_note: self.melo_lowest_note,
            melo_density: self.melo_density,
            melo_use16: self.melo_use16,
            transpose: self.transpose,
            layout: self.layout,
            bass_row: self.bass_row,
            drums_row: self.drums_row,
        };
        (overrides != RegenOverrides::default()).then_some(overrides)
    }

    /// The selected freeze tokens in row order.
    pub fn freeze_tokens(&self) -> Vec<FreezeToken> {
        let selected = [
            (self.freeze_melody, FreezeToken::Lane(Lane::Melody)),
            (self.freeze_bass, FreezeToken::Lane(Lane::Bass)),
            (self.freeze_sub, FreezeToken::Lane(Lane::Sub)),
            (self.freeze_drums, FreezeToken::Lane(Lane::Drums)),
            (self.freeze_reverb, FreezeToken::Lane(Lane::Reverb)),
            (self.freeze_timing, FreezeToken::Timing),
            (self.freeze_channel[0], FreezeToken::Channel(1)),
            (self.freeze_channel[1], FreezeToken::Channel(2)),
            (self.freeze_channel[2], FreezeToken::Channel(3)),
            (self.freeze_channel[3], FreezeToken::Channel(4)),
        ];
        selected
            .into_iter()
            .filter_map(|(selected, token)| selected.then_some(token))
            .collect()
    }

    fn freeze_slot(&mut self, row: Row) -> Option<&mut bool> {
        match row {
            Row::FreezeMelody => Some(&mut self.freeze_melody),
            Row::FreezeBass => Some(&mut self.freeze_bass),
            Row::FreezeSub => Some(&mut self.freeze_sub),
            Row::FreezeDrums => Some(&mut self.freeze_drums),
            Row::FreezeReverb => Some(&mut self.freeze_reverb),
            Row::FreezeTiming => Some(&mut self.freeze_timing),
            Row::FreezeChannel1 => Some(&mut self.freeze_channel[0]),
            Row::FreezeChannel2 => Some(&mut self.freeze_channel[1]),
            Row::FreezeChannel3 => Some(&mut self.freeze_channel[2]),
            Row::FreezeChannel4 => Some(&mut self.freeze_channel[3]),
            _ => None,
        }
    }

    /// Toggle one freeze row's selection.
    pub fn toggle_freeze(&mut self, row: Row) {
        if let Some(target) = self.freeze_slot(row) {
            *target = !*target;
        }
    }

    /// Unselect one freeze row.
    pub fn clear_freeze(&mut self, row: Row) {
        if let Some(target) = self.freeze_slot(row) {
            *target = false;
        }
    }

    /// Toggle an optional boolean override: `unchanged` becomes `on`, then
    /// toggles between `on` and `off`.
    pub fn toggle_use16(&mut self) {
        self.melo_use16 = Some(!self.melo_use16.unwrap_or(false));
    }

    /// Toggle the keep-seed boolean only while the seed is blank.
    pub fn toggle_keep_seed(&mut self) -> bool {
        if !self.seed_blank() {
            return false;
        }
        self.keep_seed = !self.keep_seed;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::library::Library;

    #[test]
    fn seed_and_keep_seed_never_conflict_and_overflow_keeps_the_previous_value() {
        let mut form = RegenerationForm::default();
        assert_eq!(form.seed_request(), (None, false));
        assert!(form.toggle_keep_seed());
        assert_eq!(form.seed_request(), (None, true));
        assert!(form.append_seed_digit(4).is_ok());
        assert!(form.append_seed_digit(2).is_ok());
        assert_eq!(form.seed_request(), (Some(42), false));
        assert!(
            !form.toggle_keep_seed(),
            "keep seed is inactive with a seed"
        );
        assert!(form.keep_seed, "the inactive toggle keeps its state");
        form.backspace_seed();
        assert_eq!(form.seed_text, "4");
        form.backspace_seed();
        assert!(form.seed_blank());
        assert_eq!(form.seed_request(), (None, true), "blank returns to toggle");
        form.seed_text = u64::MAX.to_string();
        assert!(form.append_seed_digit(1).is_err());
        assert_eq!(form.seed_text, u64::MAX.to_string());
    }

    #[test]
    fn freeze_tokens_follow_row_order() {
        let mut form = RegenerationForm::default();
        for row in [
            Row::FreezeChannel4,
            Row::FreezeMelody,
            Row::FreezeTiming,
            Row::FreezeChannel2,
            Row::FreezeBass,
        ] {
            form.toggle_freeze(row);
        }
        assert_eq!(
            form.freeze_tokens(),
            vec![
                FreezeToken::Lane(Lane::Melody),
                FreezeToken::Lane(Lane::Bass),
                FreezeToken::Timing,
                FreezeToken::Channel(2),
                FreezeToken::Channel(4),
            ]
        );
        assert_eq!(
            form.value_text(Row::FreezeMelody, &Library::default()),
            "[x]"
        );
        form.clear_freeze(Row::FreezeMelody);
        assert_eq!(
            form.value_text(Row::FreezeMelody, &Library::default()),
            "[ ]"
        );
    }
}
