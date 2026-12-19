//! The live view/playback follow-ups after an operation changes the song.
//!
//! Shared by the API drain (one operation per job) and the `apply_ops` batch
//! commit (every inner result in entry order), so a new output with a live
//! follow-up is wired in exactly one place.

use super::app::App;
use super::operations::{AppOutput, FileOutput, OperationOutput};

impl App {
    /// Apply the UI-only state fixes one successful operation result owes.
    pub(crate) fn apply_operation_follow_ups(&mut self, output: &OperationOutput) {
        match output {
            OperationOutput::PatternDeleted { pattern_id, .. } => {
                self.repair_after_pattern_deleted(*pattern_id);
            }
            // An API slot removal can strand the arrangement cursor past the
            // end, exactly as the UI handler clamps it after a removal.
            OperationOutput::ArrangementSlotRemoved { .. } => {
                self.clamp_arrangement_selection();
            }
            // Step edits refresh the tracker's lane-tone echo for the cell
            // under its cursor, as grid entry does.
            OperationOutput::StepLaneNoteSet { .. }
            | OperationOutput::StepLaneCleared { .. }
            | OperationOutput::StepTimingCleared { .. }
            | OperationOutput::StepRangeDeleted { .. }
            | OperationOutput::StepRangeTransposed { .. }
            | OperationOutput::StepTimingUpdated { .. }
            | OperationOutput::LaneControlsUpdated { .. } => {
                if self.tracker.is_some() {
                    self.tracker_lane_tone = super::tracker::current_lane_tone(self);
                }
            }
            // A pattern displayed in the tracker picks up a layout change in
            // its lanes, as the params popup refreshes them.
            OperationOutput::PatternLayoutUpdated { pattern_id, .. } => {
                if self
                    .tracker
                    .as_ref()
                    .is_some_and(|tracker| tracker.pattern_id == *pattern_id)
                {
                    super::tracker::refresh_lanes(self);
                }
            }
            // A transpose commit shifts steps in place; the tracker shows
            // the shifted pitches, as the manual commit refreshes.
            OperationOutput::TransposeCommitted { changed: true, .. } => {
                if self.tracker.is_some() {
                    super::tracker::refresh_lanes(self);
                }
            }
            // A rename/delete changes the song files the Files table shows,
            // exactly as the UI handlers refresh it after their commits.
            OperationOutput::File(FileOutput::SongRenamed { changed: true, .. })
            | OperationOutput::File(FileOutput::SongDeleted { .. }) => {
                super::files::refresh(self);
            }
            // A template file change changes the Configs table exactly as
            // the UI commits refresh it after theirs.
            OperationOutput::App(AppOutput::TemplateSaved { .. })
            | OperationOutput::App(AppOutput::TemplateDeleted { .. })
            | OperationOutput::App(AppOutput::TemplateRenamed { changed: true, .. }) => {
                super::configs::refresh(self);
            }
            // Applying a template stops a running library preview, as the
            // Configs Apply handler does.
            OperationOutput::App(AppOutput::TemplateApplied { .. }) => {
                super::library::stop_preview(self);
            }
            // A library delete can strand the Library cursor past the
            // shortened list, as the UI handler clamps it.
            OperationOutput::LibraryItemDeleted { kind, .. } => {
                if self.library.page == kind.page() {
                    let page = self.library.page;
                    let len = page.len(self.library());
                    self.library.item = self.library.item.min(len.saturating_sub(1));
                }
            }
            _ => {}
        }
    }
}
