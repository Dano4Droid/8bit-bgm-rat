//! Preview and commit actions for the regeneration overlay. Both delegate to
//! the shared pattern-regeneration operation; the overlay owns only its
//! result block, inline error and pool-selection follow-up.

use crate::model::melody::CandidateStats;

use super::super::app::App;
use super::super::operations::{OperationOutput, OperationRequest, execute};
use super::RegenerationResult;
use super::form::{RegenerationForm, RegenerationTarget};

/// A committed snapshot of the form and target so the operation can run
/// without borrowing the overlay state.
fn snapshot(app: &App) -> Option<(RegenerationTarget, RegenerationForm)> {
    let state = app.regeneration.as_ref()?;
    Some((state.target.clone(), state.form.clone()))
}

fn request(
    target: &RegenerationTarget,
    form: &RegenerationForm,
    dry_run: bool,
) -> OperationRequest {
    let pattern_id = target.pattern_id();
    let (seed, keep_seed) = form.seed_request();
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed,
        seed,
        dry_run,
        overrides: form.overrides(),
        freeze: form.freeze_tokens(),
    }
}

fn set_result(app: &mut App, result: RegenerationResult) {
    if let Some(state) = app.regeneration.as_mut() {
        state.error = None;
        state.result = Some(result);
    }
}

fn set_error(app: &mut App, message: String) {
    if let Some(state) = app.regeneration.as_mut() {
        state.error = Some(message);
        state.result = None;
    }
}

/// Run the dry-run preview with the current form; no side effects.
pub(crate) fn preview(app: &mut App) {
    let Some((target, form)) = snapshot(app) else {
        return;
    };
    match execute(app, request(&target, &form, true)) {
        Ok(OperationOutput::PatternRegenerationPreviewed {
            seed, candidate, ..
        }) => {
            set_result(
                app,
                RegenerationResult {
                    header: format!("Preview — seed {seed}"),
                    candidate,
                },
            );
        }
        Ok(_) => set_error(app, "unexpected regeneration preview result".to_owned()),
        Err(error) => set_error(app, error.message()),
    }
}

/// Commit the current form through the existing regeneration operation. The
/// overlay stays open; a successful commit selects the regenerated pattern.
pub(crate) fn commit(app: &mut App) {
    let Some((target, form)) = snapshot(app) else {
        return;
    };
    match execute(app, request(&target, &form, false)) {
        Ok(output) => {
            let OperationOutput::PatternRegenerated {
                pattern_id,
                candidate,
                ..
            } = &output
            else {
                set_error(app, "unexpected regeneration result".to_owned());
                return;
            };
            let candidate: CandidateStats = candidate.clone();
            let summary = output.summary().unwrap_or_else(|| {
                format!("Regenerated pattern \"{}\"", target_pattern_name(&target))
            });
            let pattern_id = *pattern_id;
            set_result(
                app,
                RegenerationResult {
                    header: format!("Committed — {summary}"),
                    candidate,
                },
            );
            app.pool_selection = Some(pattern_id);
        }
        Err(error) => set_error(app, error.message()),
    }
}

fn target_pattern_name(target: &RegenerationTarget) -> &str {
    match target {
        RegenerationTarget::Pattern { name, .. } => name,
    }
}
