//! The Chords sub-page: name, `bars`, the entry table and the 12-cell mask strip.

mod bars;
mod entries;
mod mask;
mod model;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use self::model::{bar_step, builtin_entry, chord_label, entries_are_valid, entry_summary};
use super::super::app::App;
use super::super::mouse::MouseAction;
use super::LibraryState;
use super::edit;
use super::rows::Page;
use super::view;
use crate::model::chord::{Chord, Role};

pub(super) use self::mask::cycle_mask;

fn selected<'a>(app: &'a App, state: &LibraryState) -> Option<&'a Chord> {
    app.library().chords.get(state.item)
}

fn selected_mut<'a>(app: &'a mut App, state: &LibraryState) -> Option<&'a mut Chord> {
    edit::library_mut(app)?.chords.get_mut(state.item)
}

/// The message every refused chord-progression edit shows while locked.
pub(crate) const LOCKED_MESSAGE: &str =
    "chord progressions are locked while patterns exist: clear the pattern pool first";

/// Whether chord-progression editing is locked: while the song's pattern
/// pool is non-empty the progressions stay frozen, so recorded entry
/// indices cannot drift. Clearing the pool is the unlock.
fn locked(app: &App) -> bool {
    app.song
        .as_ref()
        .is_some_and(|song| !song.patterns.is_empty())
}

/// Refuse a chord-progression mutation while locked, showing the lock
/// message in the inline error field. Returns whether the edit was refused;
/// a refusal pushes no undo snapshot and does not dirty the song.
pub(super) fn refuse_if_locked(app: &App, state: &mut LibraryState) -> bool {
    if locked(app) {
        state.error = Some(LOCKED_MESSAGE.to_owned());
        true
    } else {
        false
    }
}

/// Refuse a generic Library mutation routed to the Chords page while
/// locked; other pages are never refused by the chord lock.
pub(super) fn refuse_page_edit(app: &App, state: &mut LibraryState) -> bool {
    state.page == Page::Chords && refuse_if_locked(app, state)
}

/// Whether replacing the song's progressions with `incoming` would add, remove or
/// edit one while the pattern pool is non-empty, so a whole-library replacement
/// (Apply to song, Reset) must be refused until the pool is cleared.
pub(crate) fn replacement_edits_progressions(app: &App, incoming: &[Chord]) -> bool {
    app.song.as_ref().is_some_and(|song| {
        !song.patterns.is_empty() && !progressions_identical(&song.libraries.chords, incoming)
    })
}

/// Whether two progression lists hold the same ids, each with equal name, bars and
/// entries, ignoring list order. `Chord` equality covers exactly those fields.
fn progressions_identical(current: &[Chord], incoming: &[Chord]) -> bool {
    let mut current_by_id: Vec<&Chord> = current.iter().collect();
    let mut incoming_by_id: Vec<&Chord> = incoming.iter().collect();
    current_by_id.sort_by_key(|chord| chord.id);
    incoming_by_id.sort_by_key(|chord| chord.id);
    current_by_id == incoming_by_id
}

pub(super) fn draw_editor(app: &mut App, state: &LibraryState, frame: &mut Frame, area: Rect) {
    let Some(chord) = selected(app, state).cloned() else {
        frame.render_widget(Paragraph::new("no progressions"), area);
        return;
    };
    let mut lines = Vec::new();
    let name = state
        .name_field
        .as_ref()
        .map_or_else(|| chord.name.clone(), |field| field.value());
    lines.push(view::field_line(state, 0, "name", &name));
    let bars = state
        .bars_draft
        .map_or_else(|| chord.bars.to_string(), |draft| draft.to_string());
    lines.push(view::field_line(
        state,
        1,
        "bars",
        &format!("{bars} (1..=256)"),
    ));
    let entries_line = if state.row == 2 {
        format!(
            "> entries        {} of {}",
            state.entry + 1,
            chord.entries.len()
        )
    } else {
        format!("  entries        {}", chord.entries.len())
    };
    lines.push(Line::from(entries_line));

    for (index, _) in chord.entries.iter().enumerate() {
        let selected_entry = state.row == 2 && index == state.entry;
        let marker = if selected_entry { ">" } else { " " };
        let loc = chord.entries[index].loc;
        let kind = if chord.entries[index].repeat.is_some() {
            "repeat"
        } else {
            "notes"
        };
        let line = Line::from(format!(
            "{marker} {} {:>7}  {}",
            bar_step(loc),
            kind,
            entry_summary(&chord, index)
        ));
        lines.push(if selected_entry {
            line.style(Style::default().add_modifier(Modifier::REVERSED))
        } else {
            line
        });
    }

    let mask_index = lines.len();
    if let Some(entry) = chord.entries.get(state.entry)
        && let Some(mask) = entry.notes
    {
        let base = entry.base;
        let roles = mask.roles();
        let mut spans = vec![Span::raw(format!(
            "  mask {}  {}  ",
            mask.as_string(),
            chord_label(mask, base)
        ))];
        for (index, role) in roles.iter().enumerate() {
            let digit = match role {
                Role::Unused => '.',
                Role::Required => '1',
                Role::Root => '2',
                Role::Tone => '3',
                Role::Extension => '9',
            };
            let focused = state.row == 2 && state.column == index + 2;
            let style = if focused {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            };
            spans.push(Span::styled(format!("{digit} "), style));
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::from(state.error.clone().unwrap_or_else(|| {
        "a add  Del delete  Enter loc/kind  Space role  R root".to_owned()
    })));
    frame.render_widget(Paragraph::new(lines), area);

    for row in 0..3 {
        let y = area.y + row as u16;
        if y < area.bottom() {
            app.mouse.push(
                Rect::new(area.x, y, area.width, 1),
                MouseAction::LibraryField(row),
            );
        }
    }
    let first_entry_y = area.y + 3;
    for index in 0..chord.entries.len() {
        let y = first_entry_y + index as u16;
        if y < area.bottom() {
            app.mouse.push(
                Rect::new(area.x, y, area.width, 1),
                MouseAction::LibraryEntry(index),
            );
        }
    }
    if state.row == 2
        && let Some(entry) = chord.entries.get(state.entry)
        && entry.notes.is_some()
        && mask_index < usize::from(area.height)
    {
        let y = area.y + mask_index as u16;
        let x = area.x + 20;
        for cell in 0..12u16 {
            let cell_x = x + cell * 2;
            if cell_x < area.right() {
                app.mouse.push(
                    Rect::new(cell_x, y, 2, 1),
                    MouseAction::LibraryCell {
                        row: 2,
                        column: cell as usize + 2,
                    },
                );
            }
        }
    }
}

pub(super) fn key(app: &mut App, state: &mut LibraryState, key: KeyEvent) -> bool {
    match state.row {
        0 => name_row(state, key),
        1 => bars::bars_key(app, state, key),
        _ => entries::entries_key(app, state, key),
    }
}

fn name_row(state: &mut LibraryState, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Down => {
            state.row = 1;
            state.numstock = 0;
            true
        }
        KeyCode::Up => {
            state.row = 2;
            state.entry = 0;
            true
        }
        _ => false,
    }
}

/// A repeat target change, applied to the selected entry.
pub(super) fn set_repeat_target(app: &mut App, state: &mut LibraryState, target: usize) {
    if refuse_if_locked(app, state) {
        return;
    }
    let Some(chord) = selected(app, state).cloned() else {
        return;
    };
    let mut changed = chord.clone();
    let Some(entry) = changed.entries.get_mut(state.entry) else {
        return;
    };
    if entry.repeat.is_none() || target >= state.entry {
        return;
    }
    entry.repeat = Some(target);
    if !entries_are_valid(&changed) {
        state.error = Some(format!(
            "repeat target {} is not a matching span",
            bar_step(changed.entries.get(target).map_or(0, |entry| entry.loc))
        ));
        return;
    }
    if let Some(selected) = selected_mut(app, state) {
        *selected = changed;
    }
    app.mark_edited();
    state.error = None;
}

pub(super) fn control_key(_app: &mut App, _state: &mut LibraryState, _key: KeyEvent) -> bool {
    false
}

pub(super) fn add(app: &mut App, state: &mut LibraryState) {
    if refuse_if_locked(app, state) {
        return;
    }
    let builtin_len = app.builtin.chords.len();
    let (name, id) = {
        let library = app.library();
        (
            edit::unused_number(
                library.chords.iter().map(|chord| chord.name.as_str()),
                "Progression ",
            ),
            edit::next_id(library.chords.iter().map(|chord| chord.id), builtin_len),
        )
    };
    let entry = builtin_entry(app);
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.chords.push(Chord {
        id,
        name: format!("Progression {name}"),
        bars: 8,
        entries: vec![entry],
    });
    let index = library.chords.len() - 1;
    app.mark_edited();
    state.item = index;
    state.entry = 0;
    state.row = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}

pub(super) fn copy(app: &mut App, state: &mut LibraryState) {
    if refuse_if_locked(app, state) {
        return;
    }
    let builtin_len = app.builtin.chords.len();
    let Some(source) = app.library().chords.get(state.item).cloned() else {
        return;
    };
    let id = edit::next_id(
        app.library().chords.iter().map(|chord| chord.id),
        builtin_len,
    );
    let mut copy = source;
    copy.id = id;
    copy.name = format!("{} copy", copy.name);
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    library.chords.push(copy);
    let index = library.chords.len() - 1;
    app.mark_edited();
    state.item = index;
    state.entry = 0;
    state.row = 0;
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.error = None;
}

/// Mouse: select one entry row.
pub(crate) fn entry_click(app: &mut App, index: usize) {
    let mut state = std::mem::take(&mut app.library);
    state.row = 2;
    state.entry = index;
    state.focus = super::LibraryFocus::Editor;
    app.library = state;
}
