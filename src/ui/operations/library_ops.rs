//! Library structure: reads, delete/move/rename and the
//! reset-to-built-ins, for each of the seven embedded libraries.
//! Creation lives in [`super::library_create`]; field edits in
//! [`super::library_edit_ops`].
//!
//! Refusals and snapshot rules mirror the Library page handlers: one
//! undo snapshot and a dirty mark per structural change, the chord
//! lock, and the reference blockers on delete. The name editor's
//! per-session snapshot stays handler-owned through
//! [`rename_library_item_session`].

use crate::model::instrument::{INSTRUMENT_KEY_MAX, INSTRUMENT_KEY_MIN};
use crate::model::library::Library;

use super::super::app::App;
use super::super::library::Page;
use super::super::library::references;
use super::super::library::reset::merge_library;
use super::super::library::{LOCKED_MESSAGE, replacement_edits_progressions};
use super::super::tracker::bpm;
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{open_song, open_song_mut};
use super::types::{LibraryKind, OperationError};

/// Read the library the Library tab resolves: the open song's, else the
/// built-ins. Side-effect free.
pub(crate) fn get_library(app: &App) -> Result<OperationOutput, OperationError> {
    Ok(OperationOutput::LibrarySnapshot(app.library().clone()))
}

/// Read the open song's generator block beside its derived BPM.
/// Side-effect free; the block itself is unchanged and round-trippable.
pub(crate) fn get_song_generator(app: &App) -> Result<OperationOutput, OperationError> {
    let generator = open_song(app)?.generator.clone();
    Ok(OperationOutput::SongGeneratorSnapshot {
        bpm: bpm(generator.speed),
        generator,
    })
}

/// Refuse a chord-progression mutation while the pattern pool is
/// non-empty, with the lock message the Chords page shows.
pub(crate) fn refuse_chords_locked(app: &App, kind: LibraryKind) -> Result<(), OperationError> {
    if kind == LibraryKind::Chords
        && app
            .song
            .as_ref()
            .is_some_and(|song| !song.patterns.is_empty())
    {
        return Err(OperationError::Forbidden {
            message: LOCKED_MESSAGE.to_owned(),
        });
    }
    Ok(())
}

/// Delete the item `id`, refusing while the song references it.
pub(crate) fn delete_library_item(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, kind)?;
    let song = open_song(app)?;
    let index = item_index(&song.libraries, kind, id)?;
    let name = item_name(&song.libraries, kind, index);
    let blockers = references::blockers(Some(song), kind.page(), id);
    if !blockers.is_empty() {
        return Err(validation_failed(format!(
            "cannot delete {} {id}: used by {}",
            kind.name(),
            blockers.join(", ")
        )));
    }
    app.push_undo();
    remove_at(&mut open_song_mut(app)?.libraries, kind, index);
    app.mark_edited();
    Ok(OperationOutput::LibraryItemDeleted {
        kind,
        id,
        name,
        index,
    })
}

/// Move the item `id` to `to_index` in list order.
pub(crate) fn move_library_item(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
    to_index: usize,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, kind)?;
    let song = open_song(app)?;
    let from = item_index(&song.libraries, kind, id)?;
    let len = kind_len(&song.libraries, kind);
    if to_index >= len {
        return Err(validation_failed(format!(
            "to_index {to_index} is out of range for the {} library with {len} item(s)",
            kind.name()
        )));
    }
    let name = item_name(&song.libraries, kind, from);
    if from == to_index {
        return Ok(OperationOutput::LibraryItemMoved {
            kind,
            id,
            name,
            from,
            to: to_index,
            changed: false,
        });
    }
    app.push_undo();
    move_at(&mut open_song_mut(app)?.libraries, kind, from, to_index);
    app.mark_edited();
    Ok(OperationOutput::LibraryItemMoved {
        kind,
        id,
        name,
        from,
        to: to_index,
        changed: true,
    })
}

/// Rename the item `id` (fresh mode: snapshot only on a change).
pub(crate) fn rename_library_item(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
    name: &str,
) -> Result<OperationOutput, OperationError> {
    apply_rename(app, kind, id, name, false)
}

/// Rename session-mode, for the Library name editor: never pushes (the
/// handler took the session snapshot), always marks dirty.
pub(crate) fn rename_library_item_session(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
    name: &str,
) -> Result<OperationOutput, OperationError> {
    apply_rename(app, kind, id, name, true)
}

fn apply_rename(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
    name: &str,
    session: bool,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, kind)?;
    let song = open_song(app)?;
    let index = item_index(&song.libraries, kind, id)?;
    let previous_name = item_name(&song.libraries, kind, index);
    let changed = previous_name != name;
    if !session && !changed {
        return Ok(OperationOutput::LibraryItemRenamed {
            kind,
            id,
            previous_name,
            name: name.to_owned(),
            changed: false,
        });
    }
    if !session {
        app.push_undo();
    }
    set_item_name(&mut open_song_mut(app)?.libraries, kind, index, name);
    app.mark_edited();
    Ok(OperationOutput::LibraryItemRenamed {
        kind,
        id,
        previous_name,
        name: name.to_owned(),
        changed,
    })
}

/// Restore the built-ins, keeping custom items at ids `>= n`.
pub(crate) fn reset_library(app: &mut App) -> Result<OperationOutput, OperationError> {
    let song = open_song(app)?;
    let merged = merge_library(&song.libraries, &app.builtin);
    if replacement_edits_progressions(app, &merged.chords) {
        return Err(OperationError::Forbidden {
            message: LOCKED_MESSAGE.to_owned(),
        });
    }
    app.push_undo();
    if let Some(song) = app.song.as_mut() {
        song.libraries = merged.clone();
    }
    app.audio.set_library(&merged);
    app.mark_edited();
    Ok(OperationOutput::LibraryReset)
}

/// The list index of the item `id` of `kind`.
pub(crate) fn item_index(
    library: &Library,
    kind: LibraryKind,
    id: u32,
) -> Result<usize, OperationError> {
    let position = match kind {
        LibraryKind::Presets => library.presets.iter().position(|item| item.id == id),
        LibraryKind::Chords => library.chords.iter().position(|item| item.id == id),
        LibraryKind::Bass => library.bass.iter().position(|item| item.id == id),
        LibraryKind::Drums => library.drums.iter().position(|item| item.id == id),
        LibraryKind::Rhythms => library.rhythms.iter().position(|item| item.id == id),
        LibraryKind::Tones => library.tones.iter().position(|item| item.id == id),
        LibraryKind::Instruments => library.instruments.iter().position(|item| item.id == id),
    };
    position.ok_or_else(|| OperationError::NotFound {
        resource: format!("{} {id}", kind.name()),
    })
}

/// The name of the item at `index` of `kind`.
pub(crate) fn item_name(library: &Library, kind: LibraryKind, index: usize) -> String {
    match kind {
        LibraryKind::Presets => library
            .presets
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Chords => library
            .chords
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Bass => library
            .bass
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Drums => library
            .drums
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Rhythms => library
            .rhythms
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Tones => library
            .tones
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
        LibraryKind::Instruments => library
            .instruments
            .get(index)
            .map_or_else(String::new, |item| item.name.clone()),
    }
}

fn set_item_name(library: &mut Library, kind: LibraryKind, index: usize, name: &str) {
    match kind {
        LibraryKind::Presets => {
            if let Some(item) = library.presets.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Chords => {
            if let Some(item) = library.chords.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Bass => {
            if let Some(item) = library.bass.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Drums => {
            if let Some(item) = library.drums.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Rhythms => {
            if let Some(item) = library.rhythms.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Tones => {
            if let Some(item) = library.tones.get_mut(index) {
                item.name = name.to_owned();
            }
        }
        LibraryKind::Instruments => {
            if let Some(item) = library.instruments.get_mut(index) {
                item.name = name.to_owned();
            }
        }
    }
}

fn remove_at(library: &mut Library, kind: LibraryKind, index: usize) {
    match kind {
        LibraryKind::Presets => {
            library.presets.remove(index);
        }
        LibraryKind::Chords => {
            library.chords.remove(index);
        }
        LibraryKind::Bass => {
            library.bass.remove(index);
        }
        LibraryKind::Drums => {
            library.drums.remove(index);
        }
        LibraryKind::Rhythms => {
            library.rhythms.remove(index);
        }
        LibraryKind::Tones => {
            library.tones.remove(index);
        }
        LibraryKind::Instruments => {
            library.instruments.remove(index);
        }
    }
}

fn move_at(library: &mut Library, kind: LibraryKind, from: usize, to: usize) {
    match kind {
        LibraryKind::Presets => move_item(&mut library.presets, from, to),
        LibraryKind::Chords => move_item(&mut library.chords, from, to),
        LibraryKind::Bass => move_item(&mut library.bass, from, to),
        LibraryKind::Drums => move_item(&mut library.drums, from, to),
        LibraryKind::Rhythms => move_item(&mut library.rhythms, from, to),
        LibraryKind::Tones => move_item(&mut library.tones, from, to),
        LibraryKind::Instruments => move_item(&mut library.instruments, from, to),
    }
}

fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    let item = items.remove(from);
    items.insert(to, item);
}

fn kind_len(library: &Library, kind: LibraryKind) -> usize {
    match kind {
        LibraryKind::Presets => library.presets.len(),
        LibraryKind::Chords => library.chords.len(),
        LibraryKind::Bass => library.bass.len(),
        LibraryKind::Drums => library.drums.len(),
        LibraryKind::Rhythms => library.rhythms.len(),
        LibraryKind::Tones => library.tones.len(),
        LibraryKind::Instruments => library.instruments.len(),
    }
}

/// The next id: one past the largest current id, never below the built-in count.
pub(crate) fn next_id(ids: impl Iterator<Item = u32>, builtin_len: usize) -> u32 {
    let floor = builtin_len.saturating_sub(1) as u32;
    ids.max().unwrap_or(floor).max(floor).saturating_add(1)
}

/// The smallest unused positive number among names of the form `<prefix> <n>`.
pub(crate) fn unused_number<'a>(names: impl Iterator<Item = &'a str>, prefix: &str) -> usize {
    let used: Vec<usize> = names
        .filter_map(|name| name.strip_prefix(prefix))
        .filter_map(|suffix| suffix.trim().parse::<usize>().ok())
        .collect();
    (1..)
        .find(|candidate| !used.contains(candidate))
        .unwrap_or(1)
}

/// The smallest drum key no instrument holds.
pub(crate) fn smallest_free_key(library: &Library) -> Option<u8> {
    (INSTRUMENT_KEY_MIN..=INSTRUMENT_KEY_MAX).find(|key| library.instrument_by_key(*key).is_none())
}

impl LibraryKind {
    /// The library kind a Library sub-page edits.
    pub(crate) fn from_page(page: Page) -> Self {
        match page {
            Page::Presets => Self::Presets,
            Page::Chords => Self::Chords,
            Page::Bass => Self::Bass,
            Page::Drums => Self::Drums,
            Page::Rhythms => Self::Rhythms,
            Page::Tones => Self::Tones,
            Page::Instruments => Self::Instruments,
        }
    }

    /// The Library sub-page this kind edits.
    pub(crate) fn page(self) -> Page {
        match self {
            Self::Presets => Page::Presets,
            Self::Chords => Page::Chords,
            Self::Bass => Page::Bass,
            Self::Drums => Page::Drums,
            Self::Rhythms => Page::Rhythms,
            Self::Tones => Page::Tones,
            Self::Instruments => Page::Instruments,
        }
    }
}
