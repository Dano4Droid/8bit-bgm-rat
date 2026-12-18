//! Preview and commit actions for the regeneration overlay. Both delegate to
//! the shared pattern-regeneration operation; the overlay owns only its
//! result block, inline error and pool-selection follow-up.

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
    let (seed, keep_seed) = form.seed_request();
    let overrides = form.overrides();
    let freeze = form.freeze_tokens();
    match target {
        RegenerationTarget::Pattern { pattern_id, .. } => OperationRequest::RegeneratePattern {
            pattern_id: *pattern_id,
            keep_seed,
            seed,
            dry_run,
            overrides,
            freeze,
        },
        RegenerationTarget::ArrangementSlot { slot, .. } => {
            OperationRequest::RegenerateArrangementSlot {
                slot: *slot,
                keep_seed,
                seed,
                dry_run,
                overrides,
                freeze,
            }
        }
    }
}

/// Refuse a slot target whose captured source pattern no longer occupies the
/// captured slot, before an operation could regenerate the wrong pattern.
fn stale_target_error(app: &App, target: &RegenerationTarget) -> Option<String> {
    let RegenerationTarget::ArrangementSlot {
        slot, pattern_id, ..
    } = target
    else {
        return None;
    };
    let song = app.song.as_ref()?;
    match song.arrangement.get(*slot) {
        None => Some(format!(
            "arrangement slot {slot} no longer exists; expected pattern {pattern_id}"
        )),
        Some(current) if current != pattern_id => Some(format!(
            "arrangement slot {slot} now references pattern {current}; expected target pattern {pattern_id}"
        )),
        Some(_) if song.pattern(*pattern_id).is_none() => Some(format!(
            "arrangement slot {slot} target pattern {pattern_id} is missing"
        )),
        Some(_) => None,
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
    if let Some(error) = stale_target_error(app, &target) {
        set_error(app, error);
        return;
    }
    match execute(app, request(&target, &form, true)) {
        Ok(OperationOutput::PatternRegenerationPreviewed {
            seed, candidate, ..
        })
        | Ok(OperationOutput::ArrangementSlotRegenerationPreviewed {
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
/// overlay stays open; a successful commit keeps selection on the result.
pub(crate) fn commit(app: &mut App) {
    let Some((target, form)) = snapshot(app) else {
        return;
    };
    if let Some(error) = stale_target_error(app, &target) {
        set_error(app, error);
        return;
    }
    match execute(app, request(&target, &form, false)) {
        Ok(output) => {
            let summary = output.summary().unwrap_or_else(|| {
                format!("Regenerated pattern \"{}\"", target_pattern_name(&target))
            });
            match output {
                OperationOutput::PatternRegenerated {
                    pattern_id,
                    candidate,
                    ..
                } => {
                    set_result(
                        app,
                        RegenerationResult {
                            header: format!("Committed — {summary}"),
                            candidate,
                        },
                    );
                    app.pool_selection = Some(pattern_id);
                }
                OperationOutput::ArrangementSlotRegenerated {
                    slot,
                    pattern_id,
                    cloned,
                    name,
                    candidate,
                    ..
                } => {
                    set_result(
                        app,
                        RegenerationResult {
                            header: format!("Committed — {summary}"),
                            candidate,
                        },
                    );
                    app.arrangement_selection = slot;
                    if cloned {
                        app.pool_selection = Some(pattern_id);
                        // The commit repointed this slot to the clone, so the
                        // overlay's fixed slot target advances to that clone
                        // for further previews/commits.
                        if let Some(state) = app.regeneration.as_mut()
                            && let RegenerationTarget::ArrangementSlot {
                                pattern_id: captured,
                                name: captured_name,
                                ..
                            } = &mut state.target
                        {
                            *captured = pattern_id;
                            *captured_name = name;
                        }
                    }
                }
                _ => set_error(app, "unexpected regeneration result".to_owned()),
            }
        }
        Err(error) => set_error(app, error.message()),
    }
}

fn target_pattern_name(target: &RegenerationTarget) -> &str {
    match target {
        RegenerationTarget::Pattern { name, .. }
        | RegenerationTarget::ArrangementSlot { name, .. } => name,
    }
}
