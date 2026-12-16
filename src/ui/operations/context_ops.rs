//! Pattern-context document edits: layout overrides and chord spans.
//!
//! Fresh operations snapshot only when the document changes. The tracker
//! editors (params popup layout row, chord-span editor) call the
//! `*_session` applies after their handler took the session's single
//! snapshot; those applies never push again, so a whole editor session
//! stays one undo step, exactly as today.

use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;

use super::super::app::App;
use super::outputs::OperationOutput;
use super::support::{SnapshotMode, open_song, pattern, pattern_mut, validation_failed};
use super::types::OperationError;

/// Set (`Some`) or clear (`None`) a pattern's layout override (fresh mode).
pub(crate) fn set_pattern_layout(
    app: &mut App,
    pattern_id: PatternId,
    layout: Option<Layout>,
) -> Result<OperationOutput, OperationError> {
    apply_pattern_layout(app, pattern_id, layout, SnapshotMode::Fresh)
}

/// Session-mode layout apply for the tracker params popup: the handler has
/// already taken the session snapshot and marks dirty on every write, so
/// this apply never pushes and always marks.
pub(crate) fn set_pattern_layout_session(
    app: &mut App,
    pattern_id: PatternId,
    layout: Option<Layout>,
) -> Result<OperationOutput, OperationError> {
    apply_pattern_layout(app, pattern_id, layout, SnapshotMode::Session)
}

fn apply_pattern_layout(
    app: &mut App,
    pattern_id: PatternId,
    layout: Option<Layout>,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    if let Some(layout) = layout
        && !Layout::ALL.contains(&layout)
    {
        return Err(validation_failed(
            "layout is not one of the six legal channel layouts",
        ));
    }
    let found = pattern(open_song(app)?, pattern_id)?;
    let name = found.name.clone();
    let changed = found.layout != layout;
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::PatternLayoutUpdated {
            pattern_id,
            name,
            layout,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let target = pattern_mut(app, pattern_id)?;
    target.layout = layout;
    app.mark_edited();
    Ok(OperationOutput::PatternLayoutUpdated {
        pattern_id,
        name,
        layout,
        changed,
    })
}

/// Write a chord span at `loc` (fresh mode).
pub(crate) fn set_chord_span(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
    notes: ChordMask,
    base: Option<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_chord_span(app, pattern_id, loc, notes, base, SnapshotMode::Fresh)
}

/// Session-mode span write for the chord-span editor: the handler checks
/// the no-op case before taking the session snapshot, so this apply never
/// pushes and marks dirty exactly when it changes a span.
pub(crate) fn set_chord_span_session(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
    notes: ChordMask,
    base: Option<u8>,
) -> Result<OperationOutput, OperationError> {
    apply_chord_span(app, pattern_id, loc, notes, base, SnapshotMode::Session)
}

fn apply_chord_span(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
    notes: ChordMask,
    base: Option<u8>,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    if loc >= 16 {
        return Err(validation_failed(format!(
            "chord span loc {loc} is out of range 0..16"
        )));
    }
    // No required/tone check here: the manual span editor writes whatever
    // mask its resolved progression entry carries (root-only masks included),
    // and the operation must not be stricter than the action it replaces.
    if let Some(base) = base
        && !notes.base_fits(base)
    {
        return Err(validation_failed("chord span base does not fit the mask"));
    }
    let found = pattern(open_song(app)?, pattern_id)?;
    let name = found.name.clone();
    let before = &found.chord_spans;
    // An empty pattern grows only its step-0 span, as the editor has always
    // written it; otherwise the span at `loc` is replaced or inserted sorted.
    let (actual_loc, updated) = if before.is_empty() {
        (0, false)
    } else if let Some(existing) = before.iter().find(|span| span.loc == loc) {
        if existing.notes == notes && existing.base == base {
            return Ok(OperationOutput::ChordSpanSet {
                pattern_id,
                name,
                loc,
                updated: false,
                changed: false,
            });
        }
        (loc, true)
    } else {
        (loc, false)
    };
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let target = pattern_mut(app, pattern_id)?;
    if target.chord_spans.is_empty() {
        target.chord_spans.push(ChordSpan {
            loc: 0,
            notes,
            base,
        });
    } else if let Some(existing) = target
        .chord_spans
        .iter_mut()
        .find(|span| span.loc == actual_loc)
    {
        existing.notes = notes;
        existing.base = base;
    } else {
        let at = target
            .chord_spans
            .iter()
            .position(|span| span.loc > actual_loc)
            .unwrap_or(target.chord_spans.len());
        target.chord_spans.insert(
            at,
            ChordSpan {
                loc: actual_loc,
                notes,
                base,
            },
        );
    }
    app.mark_edited();
    Ok(OperationOutput::ChordSpanSet {
        pattern_id,
        name,
        loc: actual_loc,
        updated,
        changed: true,
    })
}

/// Delete the chord span at `loc` (fresh mode).
pub(crate) fn delete_chord_span(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
) -> Result<OperationOutput, OperationError> {
    apply_delete_chord_span(app, pattern_id, loc, SnapshotMode::Fresh)
}

/// Session-mode span delete for the chord-span editor (see
/// [`set_chord_span_session`]).
pub(crate) fn delete_chord_span_session(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
) -> Result<OperationOutput, OperationError> {
    apply_delete_chord_span(app, pattern_id, loc, SnapshotMode::Session)
}

fn apply_delete_chord_span(
    app: &mut App,
    pattern_id: PatternId,
    loc: u8,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    let found = pattern(open_song(app)?, pattern_id)?;
    let name = found.name.clone();
    let index = found
        .chord_spans
        .iter()
        .position(|span| span.loc == loc)
        .ok_or_else(|| OperationError::NotFound {
            resource: format!("chord span at step {loc}"),
        })?;
    if loc == 0 && found.chord_spans.len() > 1 {
        return Err(validation_failed("cannot delete the step-0 span"));
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let target = pattern_mut(app, pattern_id)?;
    target.chord_spans.remove(index);
    app.mark_edited();
    Ok(OperationOutput::ChordSpanDeleted {
        pattern_id,
        name,
        loc,
    })
}
