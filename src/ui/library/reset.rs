//! Deleting one library item and resetting the library to the built-ins.

use std::collections::HashSet;

use super::super::app::App;
use super::edit;
use super::rows::Page;
use super::{LOCKED_MESSAGE, LibraryState, preview, replacement_edits_progressions};
use crate::model::instrument::Instrument;
use crate::model::library::Library;

/// Delete the selected item after its references were checked.
pub(super) fn delete(app: &mut App, state: &mut LibraryState) {
    edit::snapshot(app);
    let Some(library) = edit::library_mut(app) else {
        return;
    };
    match state.page {
        Page::Presets => remove(&mut library.presets, state.item),
        Page::Chords => remove(&mut library.chords, state.item),
        Page::Bass => remove(&mut library.bass, state.item),
        Page::Drums => remove(&mut library.drums, state.item),
        Page::Rhythms => remove(&mut library.rhythms, state.item),
        Page::Tones => remove(&mut library.tones, state.item),
        Page::Instruments => remove(&mut library.instruments, state.item),
    }
    app.mark_edited();
    state.snapshot_taken = false;
    edit::leave_name_row(state);
    state.row = 0;
    let len = state.page.len(app.library());
    state.item = state.item.min(len.saturating_sub(1));
    state.error = None;
}

fn remove<T>(items: &mut Vec<T>, index: usize) {
    if index < items.len() {
        items.remove(index);
    }
}

/// Restore the built-ins at ids `0..n-1`, keeping custom items at ids `>= n`.
pub(super) fn reset(app: &mut App, state: &mut LibraryState) {
    preview::stop(app);
    let (Some(song), builtin) = (app.song.as_ref(), &app.builtin) else {
        state.error = Some("open a song to edit its library".to_owned());
        return;
    };
    let library = song.libraries.clone();
    let merged = merge_library(&library, builtin);
    if replacement_edits_progressions(app, &merged.chords) {
        state.error = Some(LOCKED_MESSAGE.to_owned());
        return;
    }
    edit::snapshot(app);
    if let Some(song) = app.song.as_mut() {
        song.libraries = merged.clone();
    }
    app.audio.set_library(&merged);
    app.mark_edited();
    state.snapshot_taken = false;
    state.error = None;
    let len = state.page.len(app.library());
    state.item = state.item.min(len.saturating_sub(1));
}

fn merge_library(current: &Library, builtin: &Library) -> Library {
    Library {
        presets: merge(&builtin.presets, &current.presets, |item| item.id),
        chords: merge(&builtin.chords, &current.chords, |item| item.id),
        bass: merge(&builtin.bass, &current.bass, |item| item.id),
        drums: merge(&builtin.drums, &current.drums, |item| item.id),
        rhythms: merge(&builtin.rhythms, &current.rhythms, |item| item.id),
        tones: merge(&builtin.tones, &current.tones, |item| item.id),
        instruments: merge_instruments(&builtin.instruments, &current.instruments),
    }
}

fn merge<T: Clone>(builtin: &[T], current: &[T], id: impl Fn(&T) -> u32) -> Vec<T> {
    let builtin_len = builtin.len() as u32;
    let mut items: Vec<T> = builtin.to_vec();
    items.extend(
        current
            .iter()
            .filter(|item| id(item) >= builtin_len)
            .cloned(),
    );
    items.sort_by_key(|item| id(item));
    items
}

/// Instruments are addressed by key, so a restored built-in whose key a kept custom
/// instrument already holds takes the smallest free key instead.
fn merge_instruments(builtin: &[Instrument], current: &[Instrument]) -> Vec<Instrument> {
    let builtin_len = builtin.len() as u32;
    let kept: Vec<Instrument> = current
        .iter()
        .filter(|instrument| instrument.id >= builtin_len)
        .cloned()
        .collect();
    let mut used: HashSet<u8> = kept.iter().map(|instrument| instrument.key).collect();
    let mut restored = Vec::with_capacity(builtin.len());
    for instrument in builtin {
        let mut item = instrument.clone();
        if used.contains(&item.key)
            && let Some(free) = (1..=15).find(|key| !used.contains(key))
        {
            item.key = free;
        }
        used.insert(item.key);
        restored.push(item);
    }
    let mut items = restored;
    items.extend(kept);
    items.sort_by_key(|instrument| instrument.id);
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::defaults::builtin_library;

    #[test]
    fn reset_restores_edited_builtins_and_keeps_custom_items() {
        let mut current = builtin_library().unwrap();
        current.tones[0].name = "edited".into();
        let mut custom = current.tones[0].clone();
        custom.id = 20;
        custom.name = "custom".into();
        current.tones.push(custom);
        current.tones.remove(3);
        let builtin = builtin_library().unwrap();
        let merged = merge_library(&current, &builtin);
        assert_eq!(merged.tones.len(), builtin.tones.len() + 1);
        assert_eq!(merged.tones[0].name, builtin.tones[0].name);
        assert!(merged.tones.iter().any(|tone| tone.id == 20));
        assert!(merged.tones.iter().any(|tone| tone.id == 3));
    }

    #[test]
    fn a_custom_instrument_keeps_its_key_and_a_restored_builtin_takes_a_free_one() {
        let builtin = builtin_library().unwrap();
        let mut current = builtin.clone();
        current.instruments.clear();
        let mut custom = builtin.instruments[0].clone();
        custom.id = 99;
        custom.key = 1;
        current.instruments.push(custom);
        let merged = merge_instruments(&builtin.instruments, &current.instruments);
        let restored = merged
            .iter()
            .find(|instrument| instrument.id == 0)
            .expect("builtin restored");
        assert_ne!(restored.key, 1);
        let keys: HashSet<u8> = merged.iter().map(|instrument| instrument.key).collect();
        assert_eq!(keys.len(), merged.len(), "no duplicate keys");
    }
}
