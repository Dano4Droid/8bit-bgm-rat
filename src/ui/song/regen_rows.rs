//! Song-page regen-row toggles: with the pool focused, `b` and `d` store a generated
//! pattern's next bass/drums row without touching its steps. The next regeneration or
//! rebuild applies the stored choice. Hand-made patterns have no origin and ignore both.

use crate::model::song::RowChoice;

use super::super::app::App;

/// The lane whose stored regen row a toggle flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lane {
    Bass,
    Drums,
}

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
        self.toggle_regen_row(Lane::Bass);
    }

    /// Flip the selected pool pattern's stored drums regen row.
    pub(crate) fn toggle_drums_regen_row(&mut self) {
        self.toggle_regen_row(Lane::Drums);
    }

    /// Store the flipped row for `lane` only: one undo snapshot, the dirty flag, then
    /// the status message (marking edited clears the previous message, so it comes
    /// after). A pattern with no origin is left entirely alone.
    fn toggle_regen_row(&mut self, lane: Lane) {
        let Some(id) = self.selected_pool() else {
            return;
        };
        let Some(current) = self
            .song
            .as_ref()
            .and_then(|song| song.pattern(id))
            .and_then(|pattern| pattern.origin.as_ref())
            .map(|origin| match lane {
                Lane::Bass => origin.bass_row,
                Lane::Drums => origin.drums_row,
            })
        else {
            return;
        };
        let next = match current {
            RowChoice::Basic => RowChoice::Final,
            RowChoice::Final => RowChoice::Basic,
        };
        self.push_undo();
        if let Some(origin) = self
            .song
            .as_mut()
            .and_then(|song| song.patterns.iter_mut().find(|pattern| pattern.id == id))
            .and_then(|pattern| pattern.origin.as_mut())
        {
            match lane {
                Lane::Bass => origin.bass_row = next,
                Lane::Drums => origin.drums_row = next,
            }
        }
        self.mark_edited();
        let lane_label = match lane {
            Lane::Bass => "bass",
            Lane::Drums => "drums",
        };
        self.set_status(format!(
            "{lane_label} regen row {} - regenerate to apply",
            row_label(next)
        ));
    }
}
