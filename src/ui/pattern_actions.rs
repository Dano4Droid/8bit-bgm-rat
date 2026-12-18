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
/// (overrides, freeze, explicit seed) when one exists. A blank retained seed
/// keeps the shortcut's own keep-seed meaning; an explicit retained seed is
/// sent by both shortcuts with `keep_seed: false`.
pub(crate) fn regenerate_tracker(app: &mut App, pattern_id: PatternId, keep_seed: bool) {
    let retained = app
        .tracker_regeneration
        .as_ref()
        .filter(|retained| retained.pattern_id == pattern_id);
    let (seed, keep_seed, overrides, freeze) = match retained {
        Some(retained) => {
            let (seed, _) = retained.form.seed_request();
            let keep_seed = if seed.is_some() { false } else { keep_seed };
            (
                seed,
                keep_seed,
                retained.form.overrides(),
                retained.form.freeze_tokens(),
            )
        }
        None => (None, keep_seed, None, Vec::new()),
    };
    if let Err(error) = execute(
        app,
        OperationRequest::RegeneratePattern {
            pattern_id,
            keep_seed,
            seed,
            dry_run: false,
            overrides,
            freeze,
        },
    ) {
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
