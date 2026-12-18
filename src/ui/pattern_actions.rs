//! Pattern-level actions shared by the tracker and the generator
//! overlay: Regenerate (new or same seed) and Rebuild accompaniment.
//! Both delegate to the shared operation layer; failures surface as
//! the status line, exactly as the direct handlers showed them.

use crate::model::ids::PatternId;

use super::app::App;
use super::operations::{OperationRequest, RegenOverrides, execute};

/// The overlay's melody fields that override `origin.params` for a regeneration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MelodyOverrides {
    pub melo_density: u8,
    pub melo_use16: bool,
    pub melo_lowest_note: u8,
}

/// The Tracker's quick regeneration: apply the pattern's retained form
/// through the shared regeneration request mapping.
pub(crate) fn regenerate_tracker(app: &mut App, pattern_id: PatternId, keep_seed: bool) {
    let request = super::regeneration::tracker_quick_request(app, pattern_id, keep_seed);
    if let Err(error) = execute(app, request) {
        app.set_status(error.message());
    }
}

/// Regenerate with the overlay's melody fields layered over the stored settings.
pub(crate) fn regenerate_with(
    app: &mut App,
    pattern_id: PatternId,
    keep_seed: bool,
    overrides: Option<MelodyOverrides>,
) {
    let overrides = overrides.map(|overrides| RegenOverrides {
        melo_density: Some(overrides.melo_density),
        melo_use16: Some(overrides.melo_use16),
        melo_lowest_note: Some(overrides.melo_lowest_note),
        ..RegenOverrides::default()
    });
    if let Err(error) = execute(
        app,
        OperationRequest::RegeneratePattern {
            pattern_id,
            keep_seed,
            seed: None,
            dry_run: false,
            overrides,
            freeze: Vec::new(),
        },
    ) {
        app.set_status(error.message());
    }
}

/// Keep the pattern's melody and re-roll its accompaniment.
pub(crate) fn rebuild(app: &mut App, pattern_id: PatternId) {
    if let Err(error) = execute(app, OperationRequest::RebuildPattern { pattern_id }) {
        app.set_status(error.message());
    }
}
