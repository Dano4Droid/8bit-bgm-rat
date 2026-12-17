//! Chord-progression edits: bars, entries and mask roles.
//!
//! Every write mirrors the Chords page handler it replaces — same
//! validation messages, same lock refusal, one undo snapshot per
//! change — except the repeat-target set, which carries the handler's
//! carve-out: it marks dirty and takes no snapshot. Mask-role writes
//! also serve the mask strip through the session apply, whose handler
//! owns the one-snapshot-per-session rule.

use crate::model::chord::{Chord, ChordEntry, ChordMask, Role};
use crate::model::validation::validate_chord_rules;

use super::super::app::App;
use super::super::library::chords::model::{
    bar_step, builtin_mask, change_bars, end_step, entries_are_valid,
};
use super::library_ops::{item_index, next_id, refuse_chords_locked};
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{SnapshotMode, open_song, open_song_mut};
use super::types::{LibraryKind, OperationError};

fn chord_index(app: &App, id: u32) -> Result<usize, OperationError> {
    item_index(&open_song(app)?.libraries, LibraryKind::Chords, id)
}

fn entry_at(entries: &[ChordEntry], index: usize) -> Result<&ChordEntry, OperationError> {
    entries
        .get(index)
        .ok_or_else(|| validation_failed(format!("entry index {index} is out of range")))
}

/// Set a progression's `bars` with the bars-row commit rules.
pub(crate) fn set_chord_bars(
    app: &mut App,
    id: u32,
    bars: u16,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    let mut changed = current.clone();
    change_bars(&mut changed, bars).map_err(validation_failed)?;
    if changed.bars == current.bars {
        return Ok(OperationOutput::ChordBarsSet {
            id,
            name: current.name,
            bars: current.bars,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index].bars = changed.bars;
    app.mark_edited();
    Ok(OperationOutput::ChordBarsSet {
        id,
        name: current.name,
        bars: changed.bars,
        changed: true,
    })
}

/// Create a whole chord progression in one atomic call, appending it to
/// the chord library under the auto-allocated next id.
pub(crate) fn create_chord_progression(
    app: &mut App,
    name: String,
    bars: u16,
    entries: Vec<ChordEntry>,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    validate_chord_rules(bars, &entries).map_err(|error| validation_failed(error.to_string()))?;
    let id = next_id(
        open_song(app)?.libraries.chords.iter().map(|item| item.id),
        app.builtin.chords.len(),
    );
    let chord = Chord {
        id,
        name: name.clone(),
        bars,
        entries,
    };
    app.push_undo();
    open_song_mut(app)?.libraries.chords.push(chord);
    app.mark_edited();
    let index = item_index(&open_song(app)?.libraries, LibraryKind::Chords, id)?;
    Ok(OperationOutput::LibraryItemAdded {
        kind: LibraryKind::Chords,
        id,
        name,
        index,
    })
}

/// Append an entry at the first free bar boundary at or after the bar
/// holding entry `at_index`, exactly like the page's add-entry key.
pub(crate) fn add_chord_entry(
    app: &mut App,
    id: u32,
    at_index: usize,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    entry_at(&current.entries, at_index)?;
    let start_bar = usize::from(current.entries[at_index].loc / 16);
    let mut loc = None;
    for bar in start_bar..usize::from(current.bars) {
        let candidate = (bar * 16) as u16;
        if !current.entries.iter().any(|entry| entry.loc == candidate) {
            loc = Some(candidate);
            break;
        }
    }
    let Some(loc) = loc else {
        return Err(validation_failed(
            "no free bar boundary before the progression end",
        ));
    };
    let mut changed = current.clone();
    let entry = ChordEntry::notes(loc, builtin_mask(app), None);
    let insert = changed
        .entries
        .iter()
        .position(|candidate| candidate.loc > loc)
        .unwrap_or(changed.entries.len());
    for candidate in &mut changed.entries {
        if let Some(target) = candidate.repeat
            && target >= insert
        {
            candidate.repeat = Some(target + 1);
        }
    }
    changed.entries.insert(insert, entry);
    if !entries_are_valid(&changed) {
        return Err(validation_failed("the new entry would break a span"));
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index] = changed;
    app.mark_edited();
    Ok(OperationOutput::ChordEntryAdded {
        id,
        name: current.name,
        index: insert,
    })
}

/// Delete entry `index` of a chord progression.
pub(crate) fn delete_chord_entry(
    app: &mut App,
    id: u32,
    entry_index: usize,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    entry_at(&current.entries, entry_index)?;
    if current.entries.len() <= 1 {
        return Err(validation_failed("a progression needs at least one entry"));
    }
    if current
        .entries
        .iter()
        .any(|entry| entry.repeat == Some(entry_index))
    {
        return Err(validation_failed("another entry repeats this one"));
    }
    let mut changed = current.clone();
    changed.entries.remove(entry_index);
    for candidate in &mut changed.entries {
        if let Some(target) = candidate.repeat
            && target > entry_index
        {
            candidate.repeat = Some(target - 1);
        }
    }
    if !entries_are_valid(&changed) {
        return Err(validation_failed("deleting that entry would break a span"));
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index] = changed;
    app.mark_edited();
    Ok(OperationOutput::ChordEntryDeleted {
        id,
        name: current.name,
        index: entry_index,
    })
}

/// Move entry `index` to step `loc` (entries stay sorted by loc).
pub(crate) fn set_chord_entry_loc(
    app: &mut App,
    id: u32,
    entry_index: usize,
    loc: u16,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    entry_at(&current.entries, entry_index)?;
    if loc >= end_step(current.bars) {
        return Err(validation_failed(format!(
            "step {loc} is outside 0..{}",
            end_step(current.bars)
        )));
    }
    let mut changed = current.clone();
    changed.entries[entry_index].loc = loc;
    changed.entries.sort_by_key(|entry| entry.loc);
    if !entries_are_valid(&changed) {
        return Err(validation_failed(format!(
            "step {loc} leaves an empty or unordered span"
        )));
    }
    let new_index = changed
        .entries
        .iter()
        .position(|entry| entry.loc == loc)
        .unwrap_or(entry_index);
    if changed.entries == current.entries {
        return Ok(OperationOutput::ChordEntryLocSet {
            id,
            name: current.name,
            index: new_index,
            loc,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index] = changed;
    app.mark_edited();
    Ok(OperationOutput::ChordEntryLocSet {
        id,
        name: current.name,
        index: new_index,
        loc,
        changed: true,
    })
}

/// Flip entry `index` between a notes mask and a repeat of entry 0.
pub(crate) fn toggle_chord_entry_kind(
    app: &mut App,
    id: u32,
    entry_index: usize,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    let entry = entry_at(&current.entries, entry_index)?.clone();
    let mut changed = current.clone();
    let target = &mut changed.entries[entry_index];
    let to_repeat = if entry.notes.is_some() {
        if entry_index == 0 {
            return Err(validation_failed("a repeat needs an earlier entry"));
        }
        target.notes = None;
        target.repeat = Some(0);
        target.base = None;
        true
    } else {
        target.notes = Some(builtin_mask(app));
        target.repeat = None;
        target.base = None;
        false
    };
    if !entries_are_valid(&changed) {
        return Err(validation_failed("that entry kind is not valid here"));
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index] = changed;
    app.mark_edited();
    Ok(OperationOutput::ChordEntryKindToggled {
        id,
        name: current.name,
        index: entry_index,
        to_repeat,
    })
}

/// Point repeat entry `index` at entry `target`. Carve-out inherited
/// from the page handler: no undo snapshot, dirty on every apply.
pub(crate) fn set_chord_entry_repeat(
    app: &mut App,
    id: u32,
    entry_index: usize,
    target: usize,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    let entry = entry_at(&current.entries, entry_index)?;
    let Some(previous) = entry.repeat else {
        return Err(validation_failed(format!(
            "entry {entry_index} is not a repeat entry"
        )));
    };
    if target >= entry_index {
        return Err(validation_failed(format!(
            "repeat target {target} must be before entry {entry_index}"
        )));
    }
    let mut changed = current.clone();
    changed.entries[entry_index].repeat = Some(target);
    if !entries_are_valid(&changed) {
        return Err(validation_failed(format!(
            "repeat target {} is not a matching span",
            bar_step(changed.entries.get(target).map_or(0, |entry| entry.loc))
        )));
    }
    let chord = &mut open_song_mut(app)?.libraries.chords[index];
    chord.entries[entry_index].repeat = Some(target);
    app.mark_edited();
    Ok(OperationOutput::ChordEntryRepeatSet {
        id,
        name: current.name,
        index: entry_index,
        target,
        changed: target != previous,
    })
}

/// Replace entry `index`'s whole notes mask (fresh mode). The payload
/// carries no base: an explicit base the new mask cannot fit refuses
/// unchanged rather than being cleared or rewritten.
pub(crate) fn set_chord_entry_mask(
    app: &mut App,
    id: u32,
    entry_index: usize,
    notes: ChordMask,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    let entry = entry_at(&current.entries, entry_index)?.clone();
    if entry.notes.is_none() {
        return Err(validation_failed(format!(
            "entry {entry_index} has no notes mask"
        )));
    }
    if !notes.has_required_or_tone() {
        return Err(validation_failed("the new mask has no 1 or 3 cell"));
    }
    if let Some(base) = entry.base
        && !notes.base_fits(base)
    {
        return Err(validation_failed(format!(
            "base {base} does not land on a 1, 2 or 3 cell in the new mask"
        )));
    }
    if entry.notes == Some(notes) {
        return Ok(OperationOutput::ChordEntryMaskSet {
            id,
            name: current.name,
            index: entry_index,
            changed: false,
        });
    }
    app.push_undo();
    open_song_mut(app)?.libraries.chords[index].entries[entry_index].notes = Some(notes);
    app.mark_edited();
    Ok(OperationOutput::ChordEntryMaskSet {
        id,
        name: current.name,
        index: entry_index,
        changed: true,
    })
}

/// Set one mask cell role (fresh mode).
pub(crate) fn set_chord_entry_role(
    app: &mut App,
    id: u32,
    entry_index: usize,
    cell: usize,
    role: Role,
) -> Result<OperationOutput, OperationError> {
    apply_role(app, id, entry_index, cell, role, SnapshotMode::Fresh)
}

/// Mask-role session apply for the Chords mask strip: never pushes.
pub(crate) fn set_chord_entry_role_session(
    app: &mut App,
    id: u32,
    entry_index: usize,
    cell: usize,
    role: Role,
) -> Result<OperationOutput, OperationError> {
    apply_role(app, id, entry_index, cell, role, SnapshotMode::Session)
}

fn apply_role(
    app: &mut App,
    id: u32,
    entry_index: usize,
    cell: usize,
    role: Role,
    mode: SnapshotMode,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, LibraryKind::Chords)?;
    if cell >= crate::model::chord::CHORD_MASK_LEN {
        return Err(validation_failed(format!(
            "cell {cell} is out of range 0..={}",
            crate::model::chord::CHORD_MASK_LEN - 1
        )));
    }
    let index = chord_index(app, id)?;
    let current = open_song(app)?.libraries.chords[index].clone();
    let entry = entry_at(&current.entries, entry_index)?.clone();
    let Some(mask) = entry.notes else {
        return Err(validation_failed(format!(
            "entry {entry_index} has no notes mask"
        )));
    };
    let mut roles = mask.roles();
    roles[cell] = role;
    let text: String = roles
        .iter()
        .map(|role| match role {
            Role::Unused => '0',
            Role::Required => '1',
            Role::Root => '2',
            Role::Tone => '3',
            Role::Extension => '9',
        })
        .collect();
    let mask = ChordMask::parse(&text).map_err(|error| validation_failed(error.to_string()))?;
    let mut base = entry.base;
    if role != Role::Root {
        let derived: Vec<u8> = roles
            .iter()
            .enumerate()
            .filter(|(_, candidate)| **candidate == Role::Root)
            .map(|(position, _)| position as u8)
            .collect();
        if base.is_some_and(|base| !derived.contains(&base)) {
            base = derived.last().copied();
        }
    }
    let changed = entry.notes != Some(mask) || entry.base != base;
    if mode == SnapshotMode::Fresh && !changed {
        return Ok(OperationOutput::ChordEntryRoleSet {
            id,
            name: current.name,
            index: entry_index,
            cell,
            role,
            changed: false,
        });
    }
    if mode == SnapshotMode::Fresh {
        app.push_undo();
    }
    let target = &mut open_song_mut(app)?.libraries.chords[index].entries[entry_index];
    target.notes = Some(mask);
    target.repeat = None;
    target.base = base;
    app.mark_edited();
    Ok(OperationOutput::ChordEntryRoleSet {
        id,
        name: current.name,
        index: entry_index,
        cell,
        role,
        changed,
    })
}
