//! The `App`-facing seams of the API: lazy start, endpoint lookup, clean
//! stop, and the per-iteration drain of queued jobs onto this thread. The
//! session loop calls `drain_api_requests` before/after event handling and
//! from `tick`; later tickets call `start_api` on Chat activation.

use super::server::{ApiEndpoint, ApiError};
use crate::ui::app::App;
use crate::ui::operations::execute_from_api;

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
            if let Ok(output) = &result {
                self.apply_operation_follow_ups(output);
            }
            let _ = job.reply.send(result);
            drained += 1;
        }
        drained
    }
}
