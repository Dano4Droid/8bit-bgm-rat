//! Library creation: add a default item and copy an existing one, for
//! each of the seven libraries. Defaults, names and the snapshot rule
//! mirror the Library page handlers exactly (one snapshot, dirty).

use crate::model::bass::{BassPattern, PATTERN_CELLS};
use crate::model::chord::Chord;
use crate::model::drum::{DRUM_CELLS, DrumPattern};
use crate::model::instrument::Instrument;
use crate::model::preset::Preset;
use crate::model::rhythm::{RHYTHM_STEPS, Rhythm, RhythmCell};
use crate::model::tone::{Tone, Wave};

use super::super::app::App;
use super::super::generator::GeneratorForm;
use super::super::library::chords::model::builtin_entry;
use super::library_ops::{
    item_index, next_id, refuse_chords_locked, smallest_free_key, unused_number,
};
use super::outputs::OperationOutput;
use super::support::validation_failed;
use super::support::{open_song, open_song_mut};
use super::types::{LibraryKind, OperationError};

/// Append a new item built with the page's own defaults.
pub(crate) fn add_library_item(
    app: &mut App,
    kind: LibraryKind,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, kind)?;
    let song = open_song(app)?;
    let library = &song.libraries;
    let (id, name) = match kind {
        LibraryKind::Presets => {
            let id = next_id(
                library.presets.iter().map(|item| item.id),
                app.builtin.presets.len(),
            );
            let number = unused_number(
                library.presets.iter().map(|item| item.name.as_str()),
                "Preset ",
            );
            let form = app
                .generator
                .as_ref()
                .map(|open| open.form.clone())
                .unwrap_or_else(|| GeneratorForm::from_generator(&song.generator));
            let preset = Preset {
                id,
                name: format!("Preset {number}"),
                speed: form.speed,
                chord: form.chord,
                bass: form.bass,
                bass_quantize: form.bass_quantize,
                drums: form.drums,
                melo_tone: form.melo_tone,
                sub_tone: form.sub_tone,
                melo_lowest_note: form.melo_lowest_note,
                melo_density: form.melo_density,
                melo_use16: form.melo_use16,
                layout: form.layout,
            };
            let name = preset.name.clone();
            app.push_undo();
            open_song_mut(app)?.libraries.presets.push(preset);
            (id, name)
        }
        LibraryKind::Chords => {
            let id = next_id(
                library.chords.iter().map(|item| item.id),
                app.builtin.chords.len(),
            );
            let number = unused_number(
                library.chords.iter().map(|item| item.name.as_str()),
                "Progression ",
            );
            let name = format!("Progression {number}");
            let chord = Chord {
                id,
                name: name.clone(),
                bars: 8,
                entries: vec![builtin_entry(app)],
            };
            app.push_undo();
            open_song_mut(app)?.libraries.chords.push(chord);
            (id, name)
        }
        LibraryKind::Bass => {
            let id = next_id(
                library.bass.iter().map(|item| item.id),
                app.builtin.bass.len(),
            );
            let number = unused_number(library.bass.iter().map(|item| item.name.as_str()), "Bass ");
            let name = format!("Bass {number}");
            let item = BassPattern {
                id,
                name: name.clone(),
                basic: [None; PATTERN_CELLS],
                final_row: [None; PATTERN_CELLS],
            };
            app.push_undo();
            open_song_mut(app)?.libraries.bass.push(item);
            (id, name)
        }
        LibraryKind::Drums => {
            let id = next_id(
                library.drums.iter().map(|item| item.id),
                app.builtin.drums.len(),
            );
            let number = unused_number(
                library.drums.iter().map(|item| item.name.as_str()),
                "Drums ",
            );
            let name = format!("Drums {number}");
            let item = DrumPattern {
                id,
                name: name.clone(),
                basic: [None; DRUM_CELLS],
                final_row: [None; DRUM_CELLS],
            };
            app.push_undo();
            open_song_mut(app)?.libraries.drums.push(item);
            (id, name)
        }
        LibraryKind::Rhythms => {
            let id = next_id(
                library.rhythms.iter().map(|item| item.id),
                app.builtin.rhythms.len(),
            );
            let number = unused_number(
                library.rhythms.iter().map(|item| item.name.as_str()),
                "Rhythm ",
            );
            let name = format!("Rhythm {number}");
            let item = Rhythm {
                id,
                name: name.clone(),
                steps: [RhythmCell::Hold; RHYTHM_STEPS],
            };
            app.push_undo();
            open_song_mut(app)?.libraries.rhythms.push(item);
            (id, name)
        }
        LibraryKind::Tones => {
            let id = next_id(
                library.tones.iter().map(|item| item.id),
                app.builtin.tones.len(),
            );
            let number =
                unused_number(library.tones.iter().map(|item| item.name.as_str()), "Tone ");
            let name = format!("Tone {number}");
            let item = Tone {
                id,
                name: name.clone(),
                wave: Wave::Triangle,
                attack: 0,
                decay: 0,
                sustain: 100,
                release: 0,
                vibrato: 0,
            };
            app.push_undo();
            open_song_mut(app)?.libraries.tones.push(item);
            (id, name)
        }
        LibraryKind::Instruments => {
            let Some(key) = smallest_free_key(library) else {
                return Err(validation_failed("all fifteen drum keys are taken"));
            };
            let id = next_id(
                library.instruments.iter().map(|item| item.id),
                app.builtin.instruments.len(),
            );
            let number = unused_number(
                library.instruments.iter().map(|item| item.name.as_str()),
                "Drum ",
            );
            let name = format!("Drum {number}");
            let item = Instrument {
                id,
                key,
                abbr: "DR".to_owned(),
                name: name.clone(),
                wave: Wave::Noise,
                notes: vec![36],
                decay: 16,
                sustain: 0,
                velocity: 100,
            };
            app.push_undo();
            open_song_mut(app)?.libraries.instruments.push(item);
            (id, name)
        }
    };
    app.mark_edited();
    let library = &open_song(app)?.libraries;
    let index = item_index(library, kind, id)?;
    Ok(OperationOutput::LibraryItemAdded {
        kind,
        id,
        name,
        index,
    })
}

/// Clone the item `id` under a fresh id, named `"<name> copy"`.
pub(crate) fn copy_library_item(
    app: &mut App,
    kind: LibraryKind,
    id: u32,
) -> Result<OperationOutput, OperationError> {
    refuse_chords_locked(app, kind)?;
    let song = open_song(app)?;
    let library = &song.libraries;
    let instrument_key = match kind {
        LibraryKind::Instruments => match smallest_free_key(library) {
            Some(key) => key,
            None => return Err(validation_failed("all fifteen drum keys are taken")),
        },
        _ => 0,
    };
    let from = item_index(library, kind, id)?;
    let source_name = super::library_ops::item_name(library, kind, from);
    macro_rules! cloned {
        ($vec:ident, $builtin:expr) => {{
            let mut copy = library.$vec[from].clone();
            copy.id = next_id(library.$vec.iter().map(|item| item.id), $builtin.len());
            let new_id = copy.id;
            copy.name = format!("{} copy", copy.name);
            (new_id, copy)
        }};
    }
    let (new_id, index) = match kind {
        LibraryKind::Presets => {
            let (new_id, copy) = cloned!(presets, app.builtin.presets);
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.presets.push(copy);
            (new_id, library.presets.len() - 1)
        }
        LibraryKind::Chords => {
            let (new_id, mut copy) = cloned!(chords, app.builtin.chords);
            copy.id = new_id;
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.chords.push(copy);
            (new_id, library.chords.len() - 1)
        }
        LibraryKind::Bass => {
            let (new_id, copy) = cloned!(bass, app.builtin.bass);
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.bass.push(copy);
            (new_id, library.bass.len() - 1)
        }
        LibraryKind::Drums => {
            let (new_id, copy) = cloned!(drums, app.builtin.drums);
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.drums.push(copy);
            (new_id, library.drums.len() - 1)
        }
        LibraryKind::Rhythms => {
            let (new_id, copy) = cloned!(rhythms, app.builtin.rhythms);
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.rhythms.push(copy);
            (new_id, library.rhythms.len() - 1)
        }
        LibraryKind::Tones => {
            let (new_id, copy) = cloned!(tones, app.builtin.tones);
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.tones.push(copy);
            (new_id, library.tones.len() - 1)
        }
        LibraryKind::Instruments => {
            let (new_id, mut copy) = cloned!(instruments, app.builtin.instruments);
            copy.key = instrument_key;
            app.push_undo();
            let library = &mut open_song_mut(app)?.libraries;
            library.instruments.push(copy);
            (new_id, library.instruments.len() - 1)
        }
    };
    app.mark_edited();
    let name = super::library_ops::item_name(&open_song(app)?.libraries, kind, index);
    Ok(OperationOutput::LibraryItemCopied {
        kind,
        id: new_id,
        source_id: id,
        name,
        source_name,
        index,
    })
}
