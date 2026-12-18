//! Song warnings: the latest-generation lifecycle and the live analysis read.
//!
//! The latest-generation section holds the warnings of the most recent
//! successful warning-bearing result. Recording goes through
//! [`record_latest_generation`](App::record_latest_generation) — the one
//! point GUI handlers, the API drain and `apply_ops` batch replay all reach,
//! so no caller can diverge — and clearing goes through
//! [`clear_for_restore`](App::clear_for_restore) (undo/redo restore) and
//! [`clear_for_replacement`](App::clear_for_replacement) (document
//! replacement), the same paths that invalidate every other song-derived
//! view state. Retained Tracker regeneration settings share the replacement
//! hook so API document replacement clears them too. Live analysis warnings
//! (the `Analysis` section, pool-row
//! markers, the header loop-seam line) are never cached: every render
//! computes them from the live document through the shared analysis rules.

use super::app::App;
use super::operations::OperationOutput;

impl App {
    /// Record one successful operation result's warnings. Only the
    /// warning-bearing outputs replace the section: `SongGenerated`,
    /// `PatternRegenerated` and `ArrangementSlotRegenerated`, each with its
    /// warning list even when empty (an empty list records `none`).
    /// `PatternGenerated`/`PatternRebuilt` carry no warnings and leave the
    /// section unchanged; dry-run previews never touch it. Batches replay
    /// their inner results through this same method in entry order, so the
    /// last warning-bearing inner result wins.
    pub(crate) fn record_latest_generation(&mut self, output: &OperationOutput) {
        let warnings = match output {
            OperationOutput::SongGenerated { warnings, .. } => warnings,
            OperationOutput::PatternRegenerated { candidate, .. } => &candidate.warnings,
            OperationOutput::ArrangementSlotRegenerated { candidate, .. } => &candidate.warnings,
            _ => return,
        };
        self.latest_generation_warnings = Some(warnings.clone());
    }

    /// Drop the latest-generation section and close the Warnings popup
    /// after an undo/redo restore: the restored song predates the
    /// generation that produced them, so both would describe a song that
    /// no longer exists.
    pub(crate) fn clear_for_restore(&mut self) {
        self.clear_warnings_state();
    }

    /// Drop the latest-generation section and close the Warnings popup
    /// after the open document was replaced (UI open/new or API
    /// open_song/new_song): warnings describe the previous song.
    pub(crate) fn clear_for_replacement(&mut self) {
        self.clear_warnings_state();
        // Retained Tracker regeneration settings describe the replaced
        // document's pattern ids; they must not survive a replacement.
        self.tracker_regeneration = None;
    }

    /// The shared body: both warning surfaces describe the song they were
    /// produced from and must not survive any restore or replacement.
    fn clear_warnings_state(&mut self) {
        self.latest_generation_warnings = None;
        self.warnings_open = false;
    }
}
