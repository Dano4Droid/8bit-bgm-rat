//! Tracker-originated Regeneration overlay integration: open prefilled from
//! the Tracker pattern's retained form, store the form on close only while the
//! Tracker still holds the original pattern, and map the quick key onto the
//! shared regeneration request.

use crate::model::ids::PatternId;

use super::super::app::App;
use super::super::operations::OperationRequest;
use super::form::RegenerationTarget;
use super::{RegenerationOrigin, RegenerationState, RetainedRegeneration};

/// Open the overlay for the Tracker's current pattern, prefilled from that
/// pattern's retained form when there is one.
pub(crate) fn open(app: &mut App) {
    let Some(pattern_id) = app.tracker.as_ref().map(|tracker| tracker.pattern_id) else {
        return;
    };
    let Some(name) = app
        .song
        .as_ref()
        .and_then(|song| song.pattern(pattern_id))
        .map(|pattern| pattern.name.clone())
    else {
        return;
    };
    let target = RegenerationTarget::Pattern { pattern_id, name };
    let mut state = RegenerationState::new(target, RegenerationOrigin::Tracker);
    if let Some(retained) = app
        .tracker_regeneration
        .as_ref()
        .filter(|retained| retained.pattern_id == pattern_id)
    {
        state.form = retained.form.clone();
    }
    app.regeneration = Some(state);
}

/// Store a closing Tracker-originated form under its original pattern id only
/// while the Tracker is still open on that same pattern; otherwise discard it.
pub(super) fn retain_on_close(app: &mut App, state: RegenerationState) {
    if state.origin == RegenerationOrigin::Tracker
        && let RegenerationTarget::Pattern { pattern_id, .. } = state.target
        && app
            .tracker
            .as_ref()
            .is_some_and(|tracker| tracker.pattern_id == pattern_id)
    {
        app.tracker_regeneration = Some(RetainedRegeneration {
            pattern_id,
            form: state.form,
        });
    }
}

/// The Tracker's quick regeneration request: apply the pattern's retained form
/// verbatim when one exists. An explicit retained seed is sent with
/// `keep_seed: false`; a blank retained seed uses the retained `keep seed`
/// toggle; retained overrides and freeze tokens are always included. Without a
/// retained form it is the plain next-seed request with no overrides or freeze.
pub(crate) fn quick_request(app: &App, pattern_id: PatternId) -> OperationRequest {
    let retained = app
        .tracker_regeneration
        .as_ref()
        .filter(|retained| retained.pattern_id == pattern_id);
    let (seed, keep_seed, overrides, freeze) = match retained {
        Some(retained) => {
            let (seed, keep_seed) = retained.form.seed_request();
            (
                seed,
                keep_seed,
                retained.form.overrides(),
                retained.form.freeze_tokens(),
            )
        }
        None => (None, false, None, Vec::new()),
    };
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed,
        seed,
        dry_run: false,
        overrides,
        freeze,
    }
}
