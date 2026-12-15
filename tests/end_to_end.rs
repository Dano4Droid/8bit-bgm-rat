//! Seam 17's happy path end to end: create a song, generate 12 bars, edit a pattern the
//! arrangement shares, save, export and reload, all through the shell's key handling in
//! a temp working directory (no process-wide `chdir`, no audio device).

use std::path::Path;

use bgmrat::audio::{Audio, StepPosition};
use bgmrat::model::ids::{InstrumentId, ToneId};
use bgmrat::model::note::LaneNote;
use bgmrat::storage::{list_songs, load_song, song_path};
use bgmrat::tracker::CompiledSong;
use bgmrat::tracker::compile::compile;
use bgmrat::ui::{App, Control, Screen};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// A backend that accepts every request silently, so the test never opens a device.
struct SilentAudio;

impl Audio for SilentAudio {
    fn preview_note(&mut self, _note: u8, _tone: ToneId) {}

    fn preview_instrument(&mut self, _note: u8, _instrument: InstrumentId, _tone: ToneId) {}

    fn play(
        &mut self,
        _compiled: &CompiledSong,
        _start_slot: usize,
        _end_slot: usize,
        _slice_start_tick: usize,
        _seek_tick: usize,
        _looped: bool,
    ) {
    }

    fn stop(&mut self) {}

    fn stop_preview(&mut self) {}

    fn position(&self) -> Option<StepPosition> {
        None
    }
}

fn press(app: &mut App, code: KeyCode) {
    assert_eq!(
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE)),
        Control::Continue
    );
}

fn press_with(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    assert_eq!(
        app.handle_key(KeyEvent::new(code, modifiers)),
        Control::Continue
    );
}

fn type_text(app: &mut App, text: &str) {
    for character in text.chars() {
        press(app, KeyCode::Char(character));
    }
}

/// Open the generator overlay's bars row and type `12` (Backspace zeroes the field).
fn set_bars(app: &mut App, bars: u32) {
    press(app, KeyCode::Char('g'));
    press(app, KeyCode::Down);
    press(app, KeyCode::Down);
    press(app, KeyCode::Backspace);
    for digit in bars.to_string().chars() {
        press(app, KeyCode::Char(digit));
    }
}

/// Read the note token at a compiled tick (`r` or `<name><octave>`).
fn token_at(notes: &str, tick: usize) -> &str {
    let bytes = notes.as_bytes();
    let mut index = 0;
    for current in 0..=tick {
        let start = index;
        let length = if bytes[index] == b'r' {
            1
        } else if bytes.get(index + 1) == Some(&b'#') {
            3
        } else {
            2
        };
        index += length;
        if current == tick {
            return &notes[start..index];
        }
    }
    panic!("tick {tick} is past the channel's notes");
}

fn note_token(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b",
    ];
    format!("{}{}", NAMES[usize::from(note % 12)], note / 12)
}

#[test]
fn create_generate_edit_share_save_export_and_reload() {
    let directory = tempfile::tempdir().expect("temp dir");
    let mut app = App::new(Box::new(SilentAudio), directory.path());

    // Create a song.
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    assert!(app.song().is_some(), "Ctrl+N created a song");
    assert!(app.song().unwrap().arrangement.is_empty());

    // Generate 12 bars from the Song page.
    press(&mut app, KeyCode::Char(']')); // Configs
    press(&mut app, KeyCode::Char(']')); // Song
    assert_eq!(app.tab(), bgmrat::ui::Tab::Song);
    set_bars(&mut app, 12);
    // From bars (row 2) three Ups wrap to Generate song (row 21 of 22 rows).
    for _ in 0..3 {
        press(&mut app, KeyCode::Up);
    }
    press(&mut app, KeyCode::Enter);

    let song = app.song().expect("song stays open").clone();
    assert_eq!(song.generator.bars, 12);
    assert_eq!(song.arrangement.len(), 12, "one slot per bar");
    assert_eq!(song.playback.play_start, 0);
    assert_eq!(song.playback.play_end, 11);

    // Preset 0's chord progression repeats bars, so the arrangement shares pattern
    // definitions. Open the first shared slot in the tracker.
    let shared = song.arrangement[0];
    let slots: Vec<usize> = song
        .arrangement
        .iter()
        .enumerate()
        .filter(|(_, id)| **id == shared)
        .map(|(slot, _)| slot)
        .collect();
    assert!(
        slots.len() >= 2,
        "expected a shared pattern, arrangement: {:?}",
        song.arrangement
    );
    press(&mut app, KeyCode::Tab); // arrangement pane
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.current_screen(), Screen::Tracker);
    assert_eq!(
        app.song()
            .unwrap()
            .patterns
            .iter()
            .filter(|pattern| pattern.id == shared)
            .count(),
        1,
        "the arrangement stores one definition per shared pattern"
    );

    // Write a melody note at step 0, choosing one the cell does not hold already.
    let existing = song
        .patterns
        .iter()
        .find(|pattern| pattern.id == shared)
        .unwrap()
        .steps[0]
        .melody
        .note;
    let candidates = [
        ('c', 0u8),
        ('f', 1),
        ('v', 2),
        ('g', 3),
        ('b', 4),
        ('n', 5),
        ('j', 6),
        ('m', 7),
        ('k', 8),
        (',', 9),
        ('l', 10),
        ('.', 11),
    ];
    let (key, pitch) = candidates
        .into_iter()
        .find(|(_, pitch)| LaneNote::Pitch(app.input_octave() * 12 + *pitch) != existing)
        .expect("twelve candidates cannot all match one cell");
    let note = app.input_octave() * 12 + pitch;
    press(&mut app, KeyCode::Char(key));
    press(&mut app, KeyCode::Esc);

    let edited = app.song().expect("song still open").clone();
    let pattern = edited
        .patterns
        .iter()
        .find(|pattern| pattern.id == shared)
        .expect("shared pattern exists");
    assert_eq!(pattern.steps[0].melody.note, LaneNote::Pitch(note));
    assert!(app.is_dirty());

    // Every slot that references the pattern now compiles the edited note at its start.
    let compiled = compile(&edited).expect("the edited song compiles");
    let melody = &compiled.channels[0].notes;
    let token = note_token(note);
    for slot in &slots {
        let tick = compiled.step_tick_offsets[slot * 16];
        assert_eq!(
            token_at(melody, tick),
            token,
            "slot {slot} plays the edited step: {}",
            &melody[tick.saturating_sub(4)..]
        );
    }

    // Save under a name.
    press_with(&mut app, KeyCode::Char('s'), KeyModifiers::CONTROL);
    type_text(&mut app, "Song");
    press(&mut app, KeyCode::Enter);
    assert!(!app.is_dirty());
    assert_eq!(app.filename(), Some("Song"));
    let path = song_path(directory.path(), "Song");
    assert!(path.exists());
    assert_eq!(list_songs(directory.path()).unwrap().len(), 1);
    let saved = std::fs::read(&path).expect("the saved song is on disk");
    assert_eq!(
        saved.get(..2),
        Some(&[0x1f, 0x8b][..]),
        "the saved song starts with the gzip magic"
    );

    // Export from the Export tab.
    press(&mut app, KeyCode::Char('e'));
    assert_eq!(app.tab(), bgmrat::ui::Tab::Export);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.status_message(), Some("Exported"));
    let export = std::fs::read(directory.path().join("export").join("music.json"))
        .expect("export/music.json lands in the working directory");
    assert_ne!(
        export.get(..2),
        Some(&[0x1f, 0x8b][..]),
        "the export stays plain JSON, not compressed"
    );
    let exported: serde_json::Value = serde_json::from_slice(&export).expect("valid JSON");
    let exported_notes = exported[0][0].as_str().expect("channel notes");
    for slot in &slots {
        let tick = compiled.step_tick_offsets[slot * 16];
        assert_eq!(token_at(exported_notes, tick), token);
    }

    // Reload the saved file: the model is byte-stable through load, and the Songs page
    // opens the very same document.
    let reloaded = load_song(&path).expect("the saved song loads");
    assert_eq!(reloaded, edited, "the reload equals the saved song");
    let mut reopened = App::new(Box::new(SilentAudio), directory.path());
    press(&mut reopened, KeyCode::Enter);
    assert_eq!(reopened.filename(), Some("Song"));
    assert_eq!(reopened.song(), Some(&reloaded));
    assert!(!reopened.is_dirty());
}

#[test]
fn the_working_directory_stays_untouched_until_save() {
    let directory = tempfile::tempdir().expect("temp dir");
    let mut app = App::new(Box::new(SilentAudio), directory.path());
    press_with(&mut app, KeyCode::Char('n'), KeyModifiers::CONTROL);
    press(&mut app, KeyCode::Char(']'));
    press(&mut app, KeyCode::Char(']'));
    set_bars(&mut app, 12);
    for _ in 0..3 {
        press(&mut app, KeyCode::Up);
    }
    press(&mut app, KeyCode::Enter);
    assert!(
        entries(directory.path()).is_empty(),
        "generate writes nothing"
    );
}

fn entries(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}
