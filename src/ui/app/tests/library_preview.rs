//! Seams 5, 14, 16 and 21: previews, template independence, self-contained open and
//! audition under the single note rule.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, press};
use crate::audio::AudioState;
use crate::model::defaults::builtin_library;
use crate::model::layout::Layout;
use crate::model::song::{Pattern, Playback};
use crate::ui::library::{self, LibraryFocus, Page};
use crate::ui::screen::Tab;
use crate::ui::test_support::{Call, RecordingAudio, draw};

fn on_page(app: &mut crate::ui::App, page: Page, item: usize) {
    app.set_tab(Tab::Library);
    library::show_page(app, page);
    app.library.item = item;
    app.library.focus = LibraryFocus::Editor;
    app.library.row = 1;
}

#[test]
fn a_drums_preview_replaces_playback_compiles_the_row_and_leaves_song_state_alone() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.toggle_song_transport();
    assert!(app.is_playing());
    log.borrow_mut().clear();
    let before = app.song.clone();
    let dirty = app.is_dirty();
    let undo = app.undo.len();

    on_page(&mut app, Page::Drums, 4);
    let row = app.song.as_ref().unwrap().libraries.drums[4].basic;
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Preview);
    assert_eq!(app.song, before, "preview never mutates the song");
    assert_eq!(app.is_dirty(), dirty);
    assert_eq!(app.undo.len(), undo);
    let preview = app
        .preview
        .as_ref()
        .expect("preview running")
        .pattern
        .clone();
    assert_eq!(
        preview
            .steps
            .iter()
            .filter(|step| step.drums.note.drum_key().is_some())
            .count(),
        row.iter().filter(|cell| cell.is_some()).count()
    );
    let mut temp_song = app.song.as_ref().unwrap().clone();
    temp_song.patterns = vec![preview.clone()];
    temp_song.arrangement = vec![preview.id];
    temp_song.playback = Playback {
        looping: true,
        play_start: 0,
        play_end: 0,
    };
    let compiled = crate::tracker::compile::compile(&temp_song).unwrap();
    let drums = &compiled.channels[Layout::DRUMS
        .channel(crate::model::step::Lane::Drums)
        .unwrap()];
    assert!(
        drums.notes.chars().any(|symbol| symbol != 'r'),
        "the drums channel carries the row's hits"
    );
    assert!(
        row.iter().filter(|cell| cell.is_some()).count() > 0,
        "the row has hits"
    );
    assert!(
        drums.notes.starts_with("c3"),
        "the first hit walks the Bass Drum sweep: {}",
        drums.notes
    );
    assert!(
        drums.tone.starts_with('N'),
        "the hit uses the instrument wave: {}",
        drums.tone
    );
    let melody = &compiled.channels[Layout::DRUMS
        .channel(crate::model::step::Lane::Melody)
        .unwrap()];
    assert!(melody.notes.chars().all(|symbol| symbol == 'r'));
    assert!(
        log.borrow().iter().any(|call| matches!(
            call,
            Call::Play {
                start_slot: 0,
                end_slot: 0,
                ..
            }
        )),
        "one-slot preview transport"
    );

    // A row change stops the preview; a new row retargets it.
    press(&mut app, KeyCode::Down);
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Stopped);
    assert!(app.preview.is_none());
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.preview.as_ref().unwrap().row, 2);

    // Item, sub-tab, tab and Esc all stop it.
    library::item_click(&mut app, 3);
    assert!(app.preview.is_none());
    press(&mut app, KeyCode::Char('p'));
    library::show_page(&mut app, Page::Bass);
    assert!(app.preview.is_none());
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Drums);
    press(&mut app, KeyCode::Char('p'));
    app.set_tab(Tab::Files);
    assert!(app.preview.is_none());
    app.set_tab(Tab::Library);
    library::show_page(&mut app, Page::Drums);
    press(&mut app, KeyCode::Char('p'));
    press(&mut app, KeyCode::Esc);
    assert!(app.preview.is_none());
}

#[test]
fn key_entry_during_a_preview_writes_the_cell_without_auditioning() {
    let (_directory, mut app, log) = app();
    app.new_song();
    app.new_empty_pattern();
    on_page(&mut app, Page::Drums, 4);
    press(&mut app, KeyCode::Char('p'));
    assert!(app.preview.is_some());
    let item = 4;
    let before = app.song.as_ref().unwrap().libraries.drums[item].basic;
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char('2'));
    let after = app.song.as_ref().unwrap().libraries.drums[item].basic;
    assert_ne!(before, after);
    assert!(
        log.borrow()
            .iter()
            .all(|call| !matches!(call, Call::Instrument(..)))
    );
    assert!(app.preview.is_some(), "the bar keeps playing");
}

#[test]
fn a_preview_with_audio_unavailable_keeps_the_playhead_and_requests_no_sound() {
    let directory = tempfile::tempdir().unwrap();
    let (audio, log) = RecordingAudio::with_state(AudioState::Unavailable);
    let mut app = crate::ui::App::new(Box::new(audio), directory.path());
    app.new_song();
    on_page(&mut app, Page::Drums, 4);
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(app.playing, crate::ui::playback::PlaybackKind::Preview);
    let _buffer = draw(&mut app, 100, 30);
    assert!(app.step_view.is_some(), "the playhead still advances");
    assert!(app.audio.position().is_some());
    assert!(
        log.borrow()
            .iter()
            .all(|call| !matches!(call, Call::Note(..) | Call::Instrument(..)))
    );
}

#[test]
fn a_rhythm_preview_refuses_a_hold_first_cell_and_an_empty_tone_library() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    app.song.as_mut().unwrap().libraries.rhythms[0].steps[0] =
        crate::model::rhythm::RhythmCell::Hold;
    on_page(&mut app, Page::Rhythms, 0);
    press(&mut app, KeyCode::Char('p'));
    assert!(app.preview.is_none());
    assert!(
        app.library.error.as_deref().unwrap().contains("onset"),
        "{:?}",
        app.library.error
    );

    app.library.error = None;
    app.song.as_mut().unwrap().libraries.rhythms[0].steps[0] =
        crate::model::rhythm::RhythmCell::Onset;
    app.song.as_mut().unwrap().libraries.tones.clear();
    app.library.item = 0;
    press(&mut app, KeyCode::Char('p'));
    assert!(app.preview.is_none());
    assert!(
        app.library.error.as_deref().unwrap().contains("tones"),
        "{:?}",
        app.library.error
    );
}

#[test]
fn tone_audition_uses_the_last_strip_note_else_the_lowest_note_and_reauditions_on_adsr() {
    let (_directory, mut app, log) = app();
    app.new_song();
    on_page(&mut app, Page::Tones, 5);
    let _buffer = draw(&mut app, 100, 30);
    super::click(&mut app, 2, 28); // C of the lowest octave, on this screen.
    log.borrow_mut().clear();
    app.library.row = 2; // attack
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(log.borrow().as_slice(), &[Call::Note(0, 5)]);

    log.borrow_mut().clear();
    app.library.row = 3; // decay
    press(&mut app, KeyCode::Right);
    assert!(
        matches!(log.borrow().as_slice(), [Call::Note(0, 5)]),
        "{:?}",
        log.borrow()
    );

    let (_directory, mut app, log) = super::app();
    app.new_song();
    on_page(&mut app, Page::Tones, 5);
    app.library.row = 2;
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(log.borrow().as_slice(), &[Call::Note(28, 5)]);

    // The cursor lane's tone never supplies the audition note.
    app.last_strip_note = Some(12);
    app.tracker_lane_tone = Some(5);
    log.borrow_mut().clear();
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(log.borrow().as_slice(), &[Call::Note(12, 5)]);

    // An instrument audition requests the instrument with the fallback tone.
    app.last_strip_note = None;
    log.borrow_mut().clear();
    library::show_page(&mut app, Page::Instruments);
    app.library.item = 0;
    app.library.row = 0;
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(log.borrow().as_slice(), &[Call::Instrument(28, 0, 0)]);
}

#[test]
fn an_instrument_preview_walks_the_sweep_in_tick_order() {
    let library = builtin_library().unwrap();
    let instrument = library.instrument(0).unwrap();
    let channel = crate::tracker::preview_channel(&library, 0, 28, Some(instrument)).unwrap();
    assert_eq!(instrument.notes, vec![36, 24]);
    assert!(
        channel.notes.starts_with("c3c2c2"),
        "sweep in order then the last pitch: {}",
        channel.notes
    );
}

#[test]
fn a_drum_pattern_preview_pattern_is_a_one_bar_temp_with_holds_elsewhere() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Drums, 4);
    press(&mut app, KeyCode::Char('p'));
    let pattern: Pattern = app.preview.as_ref().unwrap().pattern.clone();
    assert_eq!(pattern.steps.len(), 16);
    for lane in [
        crate::model::step::Lane::Bass,
        crate::model::step::Lane::Sub,
        crate::model::step::Lane::Reverb,
    ] {
        assert!(
            pattern
                .steps
                .iter()
                .all(|step| step.lane(lane).note == crate::model::note::LaneNote::Hold)
        );
    }
    assert_eq!(
        pattern.steps[0].drums.tone,
        Some(15),
        "drums tone id 15 when present"
    );
}

#[test]
fn a_bass_preview_fills_only_the_bass_lane_and_compiles_degrees() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    on_page(&mut app, Page::Bass, 4);
    let row = app.song.as_ref().unwrap().libraries.bass[4].basic;
    press(&mut app, KeyCode::Char('p'));
    let preview = app
        .preview
        .as_ref()
        .expect("preview running")
        .pattern
        .clone();
    assert_eq!(preview.layout, Some(Layout::NONE));
    assert_eq!(
        preview
            .steps
            .iter()
            .filter(|step| step.bass.note != crate::model::note::LaneNote::Hold)
            .count(),
        row.iter().filter(|cell| cell.is_some()).count()
    );
    for lane in [
        crate::model::step::Lane::Melody,
        crate::model::step::Lane::Sub,
        crate::model::step::Lane::Drums,
        crate::model::step::Lane::Reverb,
    ] {
        assert!(
            preview
                .steps
                .iter()
                .all(|step| step.lane(lane).note == crate::model::note::LaneNote::Hold),
            "{lane:?} holds"
        );
    }
    let mut temp = app.song.as_ref().unwrap().clone();
    temp.patterns = vec![preview.clone()];
    temp.arrangement = vec![preview.id];
    let compiled = crate::tracker::compile::compile(&temp).unwrap();
    let bass = &compiled.channels[Layout::NONE
        .channel(crate::model::step::Lane::Bass)
        .unwrap()];
    assert!(bass.notes.chars().any(|symbol| symbol != 'r'));
    let melody = &compiled.channels[Layout::NONE
        .channel(crate::model::step::Lane::Melody)
        .unwrap()];
    assert!(melody.notes.chars().all(|symbol| symbol == 'r'));
}

#[test]
fn a_rhythm_preview_fills_only_the_melody_lane_from_the_one_entry_set() {
    let (_directory, mut app, _log) = app();
    app.new_song();
    let index = app
        .song
        .as_ref()
        .unwrap()
        .libraries
        .rhythms
        .iter()
        .position(|rhythm| rhythm.starts_with_onset())
        .unwrap();
    on_page(&mut app, Page::Rhythms, index);
    press(&mut app, KeyCode::Char('p'));
    let preview = app
        .preview
        .as_ref()
        .expect("preview running")
        .pattern
        .clone();
    assert_eq!(preview.layout, Some(Layout::NONE));
    assert_eq!(
        preview.steps[0].melody.tone,
        Some(app.song.as_ref().unwrap().generator.melo_tone)
    );
    assert_eq!(preview.steps[0].melody.volume, Some(6));
    assert_eq!(preview.steps[0].melody.gate, Some(14));
    for lane in [
        crate::model::step::Lane::Bass,
        crate::model::step::Lane::Sub,
        crate::model::step::Lane::Drums,
        crate::model::step::Lane::Reverb,
    ] {
        assert!(
            preview
                .steps
                .iter()
                .all(|step| step.lane(lane).note == crate::model::note::LaneNote::Hold),
            "{lane:?} holds"
        );
    }
}
