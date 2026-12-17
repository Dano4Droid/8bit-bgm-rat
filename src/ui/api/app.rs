//! The `App`-facing seams of the API: lazy start, endpoint lookup, clean
//! stop, and the per-iteration drain of queued jobs onto this thread. The
//! session loop calls `drain_api_requests` before/after event handling and
//! from `tick`; later tickets call `start_api` on Chat activation.

use super::server::{ApiEndpoint, ApiError};
use crate::ui::app::App;
use crate::ui::operations::{AppOutput, FileOutput, OperationOutput, execute_from_api};

impl App {
    /// Lazily start the localhost HTTPS API (first Chat availability in
    /// later tickets; tests call it directly). A second call while running
    /// returns the same endpoint.
    pub fn start_api(&mut self) -> Result<ApiEndpoint, ApiError> {
        self.api.start()
    }

    /// The running API endpoint, if the server has been started.
    pub fn api_endpoint(&self) -> Option<&ApiEndpoint> {
        self.api.endpoint()
    }

    /// Stop the API server and remove its temp files. Clean quit calls this
    /// explicitly; drop covers panic unwind.
    pub fn stop_api(&mut self) {
        self.api.stop();
    }

    /// Execute every queued API job on this (UI) thread, replying to each
    /// server-thread waiter. Called on every UI loop iteration and from
    /// `tick`, so continuous input cannot starve API responses. Returns how
    /// many jobs ran.
    pub(crate) fn drain_api_requests(&mut self) -> usize {
        let mut drained = 0;
        while let Ok(job) = self.api.request_receiver.try_recv() {
            // A job the server thread abandoned (reply timeout/shutdown)
            // was already reported failed to its client: never execute it.
            if job.cancelled.load(std::sync::atomic::Ordering::SeqCst) {
                continue;
            }
            let result = execute_from_api(self, job.request);
            if let Ok(OperationOutput::PatternDeleted { pattern_id, .. }) = &result {
                self.repair_after_pattern_deleted(*pattern_id);
            }
            // An API slot removal can strand the arrangement cursor past the
            // end, exactly as the UI handler clamps it after a removal.
            if matches!(&result, Ok(OperationOutput::ArrangementSlotRemoved { .. })) {
                self.clamp_arrangement_selection();
            }
            // Step edits through the API refresh the tracker's lane-tone
            // echo for the cell under its cursor, as grid entry does.
            if self.tracker.is_some()
                && matches!(
                    &result,
                    Ok(OperationOutput::StepLaneNoteSet { .. })
                        | Ok(OperationOutput::StepLaneCleared { .. })
                        | Ok(OperationOutput::StepTimingCleared { .. })
                        | Ok(OperationOutput::StepRangeDeleted { .. })
                        | Ok(OperationOutput::StepRangeTransposed { .. })
                        | Ok(OperationOutput::StepTimingUpdated { .. })
                        | Ok(OperationOutput::LaneControlsUpdated { .. })
                )
            {
                self.tracker_lane_tone = super::super::tracker::current_lane_tone(self);
            }
            // A pattern displayed in the tracker picks up an API layout
            // change in its lanes, as the params popup refreshes them.
            if let Ok(OperationOutput::PatternLayoutUpdated { pattern_id, .. }) = &result
                && self
                    .tracker
                    .as_ref()
                    .is_some_and(|tracker| tracker.pattern_id == *pattern_id)
            {
                super::super::tracker::refresh_lanes(self);
            }
            // A rename/delete through the API changes the song files the
            // Songs table shows, exactly as the UI handlers refresh it
            // after their rename/delete commits; without this the table
            // would offer ghost rows until a manual refresh.
            if matches!(
                &result,
                Ok(OperationOutput::File(FileOutput::SongRenamed {
                    changed: true,
                    ..
                })) | Ok(OperationOutput::File(FileOutput::SongDeleted { .. }))
            ) {
                super::super::songs::refresh(self);
            }
            // A template file change through the API changes the Configs
            // table exactly as the UI commits refresh it after theirs.
            if matches!(
                &result,
                Ok(OperationOutput::App(AppOutput::TemplateSaved { .. }))
                    | Ok(OperationOutput::App(AppOutput::TemplateDeleted { .. }))
                    | Ok(OperationOutput::App(AppOutput::TemplateRenamed {
                        changed: true,
                        ..
                    }))
            ) {
                super::super::configs::refresh(self);
            }
            // Applying a template through the API stops a running library
            // preview, as the Configs Apply handler does.
            if matches!(
                &result,
                Ok(OperationOutput::App(AppOutput::TemplateApplied { .. }))
            ) {
                super::super::library::stop_preview(self);
            }
            // A library delete through the API can strand the Library
            // cursor past the shortened list, as the UI handler clamps it.
            if let Ok(OperationOutput::LibraryItemDeleted { kind, .. }) = &result
                && self.library.page == kind.page()
            {
                let len = self.library.page.len(self.library());
                self.library.item = self.library.item.min(len.saturating_sub(1));
            }
            // A transpose commit shifts steps in place; the tracker
            // shows the shifted pitches, as the manual commit refreshes.
            if matches!(
                &result,
                Ok(OperationOutput::TransposeCommitted { changed: true, .. })
            ) && self.tracker.is_some()
            {
                super::super::tracker::refresh_lanes(self);
            }
            let _ = job.reply.send(result);
            drained += 1;
        }
        drained
    }
}
