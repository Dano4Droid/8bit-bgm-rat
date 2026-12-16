//! Song-page regen-row toggles: with the pool focused, `b` and `d` store a generated
//! pattern's next bass/drums row without touching its steps. The next regeneration or
//! rebuild applies the stored choice. Hand-made patterns have no origin and ignore both.
//!
//! The flip itself lives in the shared operation layer; this module resolves
//! the selected pool pattern and owns the status wording.

use crate::model::song::RowChoice;

use super::super::app::App;
use super::super::operations::{OperationOutput, OperationRequest, RegenLane, execute};

/// The popup/status wording for a stored row choice.
pub(crate) fn row_label(row: RowChoice) -> &'static str {
    match row {
        RowChoice::Basic => "basic",
        RowChoice::Final => "final",
    }
}

impl App {
    /// Flip the selected pool pattern's stored bass regen row.
    pub(crate) fn toggle_bass_regen_row(&mut self) {
        self.toggle_regen_row(RegenLane::Bass);
    }

    /// Flip the selected pool pattern's stored drums regen row.
    pub(crate) fn toggle_drums_regen_row(&mut self) {
        self.toggle_regen_row(RegenLane::Drums);
    }

    /// Store the flipped row for `lane` only, through the operation layer:
    /// one undo snapshot, the dirty flag, then the status message (marking
    /// edited clears the previous message, so it comes after). A pattern
    /// with no origin is left entirely alone.
    fn toggle_regen_row(&mut self, lane: RegenLane) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        if let Ok(OperationOutput::PatternRegenRowToggled {
            row: Some(next),
            changed: true,
            ..
        }) = execute(
            self,
            OperationRequest::ToggleRegenRow {
                pattern_id: id,
                lane,
            },
        ) {
            self.set_status(format!(
                "{} regen row {} - regenerate to apply",
                lane.name(),
                row_label(next)
            ));
        }
    }
}
