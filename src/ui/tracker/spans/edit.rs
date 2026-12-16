//! Span-editor writes: inserting/replacing spans and deleting the highlighted one.
//!
//! The span mutations live in the shared operation layer's session applies;
//! this module keeps the editor-state logic (source resolution, the no-op
//! and step-0 refusals before the session snapshot, focus/highlight repair
//! and status wording).

use super::super::super::app::App;
use super::super::super::operations::OperationOutput;
use super::{SpanFocus, editor, ensure_push, pattern_id, source, spans_of, state_mut, uses_of};

/// Write the chosen source at the chosen step, silently replacing any span
/// there. An empty pattern first grows only its step-0 span; writing the mask
/// and base already stored at the step is a complete no-op.
pub(super) fn write(app: &mut App) {
    let Some(editor) = editor(app) else {
        return;
    };
    let Some(pattern_id) = pattern_id(app) else {
        return;
    };
    let Some((mask, base)) = source(app, &editor) else {
        return;
    };
    let before = spans_of(app, pattern_id);
    let chosen = editor.step;
    // The session snapshot must not be taken for a no-op write, so the
    // unchanged check stays here (before `ensure_push`); the mutation
    // itself — including where the span lands — is the operation's.
    if let Some(existing) = before.iter().find(|span| span.loc == chosen)
        && existing.notes == mask
        && existing.base == base
    {
        return;
    }
    let focused_loc = match editor.focus {
        SpanFocus::Span(index) => before.get(index).map(|span| span.loc),
        _ => None,
    };
    let uses = uses_of(app, pattern_id);
    ensure_push(app);
    let Some(pattern) = app
        .song
        .as_mut()
        .and_then(|song| song.patterns.iter_mut().find(|p| p.id == pattern_id))
    else {
        return;
    };
    if pattern.chord_spans.is_empty() {
        pattern.chord_spans.push(ChordSpan {
            loc: 0,
            notes: mask,
            base,
        });
    } else if let Some(existing) = pattern
        .chord_spans
        .iter_mut()
        .find(|span| span.loc == actual)
    {
        existing.notes = mask;
        existing.base = base;
    } else {
        let at = pattern
            .chord_spans
            .iter()
            .position(|span| span.loc > actual)
            .unwrap_or(pattern.chord_spans.len());
        pattern.chord_spans.insert(
            at,
            ChordSpan {
                loc: actual,
                notes: mask,
                base,
            },
        );
    }
    let after = pattern.chord_spans.clone();
    app.mark_edited();
    app.set_status(format!("span {actual} {verb} · pattern used {uses}x"));
    let highlight = after
        .iter()
        .position(|span| span.loc == actual)
        .unwrap_or(0);
    let focus = match focused_loc {
        Some(loc) => after
            .iter()
            .position(|span| span.loc == loc)
            .map_or(editor.focus, SpanFocus::Span),
        None => editor.focus,
    };
    if let Some(state) = state_mut(app) {
        state.highlight = highlight;
        state.focus = focus;
    }
}

/// Delete the highlighted span from any focus. Location 0 is refused while
/// other spans remain; deleting the sole span restores the empty state.
pub(super) fn delete(app: &mut App) {
    let Some(editor) = editor(app) else {
        return;
    };
    let Some(pattern_id) = pattern_id(app) else {
        return;
    };
    let before = spans_of(app, pattern_id);
    if before.is_empty() {
        return;
    }
    let index = editor.highlight.min(before.len() - 1);
    let target = before[index].clone();
    if target.loc == 0 && before.len() > 1 {
        app.set_status("cannot delete the step-0 span");
        return;
    }
    let uses = uses_of(app, pattern_id);
    ensure_push(app);
    if let Err(error) = context_ops::delete_chord_span_session(app, pattern_id, target.loc) {
        app.set_status(error.message());
        return;
    }
    let remaining = spans_of(app, pattern_id).len();
    app.set_status(format!(
        "span {} deleted · pattern used {uses}x",
        target.loc
    ));
    let highlight = if remaining == 0 {
        0
    } else {
        index.min(remaining - 1)
    };
    let focus = match editor.focus {
        SpanFocus::Span(i) if i == index => {
            if remaining == 0 {
                SpanFocus::Chord
            } else {
                SpanFocus::Span(highlight)
            }
        }
        SpanFocus::Span(i) if index < i => SpanFocus::Span(i - 1),
        other => other,
    };
    if let Some(state) = state_mut(app) {
        state.highlight = highlight;
        state.focus = focus;
    }
}
