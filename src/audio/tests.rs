//! Audio module tests: backend selection, silent fallback and MML transport.

use super::test_support::{FakeClock, compiled};
use super::*;
use crate::model::instrument::Instrument;
use crate::model::layout::Layout;
use crate::model::preset::Preset;
use crate::model::tone::{Tone, Wave};

#[test]
fn set_library_keeps_only_audition_families() {
    let source = Library {
        presets: vec![Preset {
            id: 4,
            name: "Preset".into(),
            speed: 216,
            chord: 0,
            bass: 0,
            bass_quantize: 1,
            drums: 0,
            melo_tone: 3,
            sub_tone: 3,
            melo_lowest_note: 28,
            melo_density: 2,
            melo_use16: true,
            layout: Layout::SUB_DRUMS,
        }],
        tones: vec![Tone {
            id: 3,
            name: "Tone".into(),
            wave: Wave::Triangle,
            attack: 0,
            decay: 0,
            sustain: 100,
            release: 0,
            vibrato: 0,
        }],
        instruments: vec![Instrument {
            id: 5,
            key: 1,
            abbr: "BD".into(),
            name: "Bass Drum".into(),
            wave: Wave::Noise,
            notes: vec![36],
            decay: 8,
            sustain: 0,
            velocity: 100,
        }],
        ..Library::default()
    };
    let mut audio = AudioSystem::silent();
    audio.set_library(&source);
    assert!(audio.library.presets.is_empty());
    assert_eq!(audio.library.tones, source.tones);
    assert_eq!(audio.library.instruments, source.instruments);
    assert_eq!(
        audio.library.tone(3).map(|tone| tone.name.as_str()),
        Some("Tone")
    );
    assert_eq!(
        audio
            .library
            .instrument(5)
            .map(|instrument| instrument.name.as_str()),
        Some("Bass Drum")
    );
}

#[test]
fn an_init_error_selects_the_silent_backend() {
    let audio = start(|| Err("no audio device".to_string()));
    assert_eq!(audio.state(), AudioState::Unavailable);
}

#[test]
fn an_init_panic_is_caught_and_selects_the_silent_backend() {
    let audio = start(|| panic!("no audio device"));
    assert_eq!(audio.state(), AudioState::Unavailable);
}

#[test]
fn guard_init_catches_an_error_or_a_panic() {
    assert!(!guard_init(|| Err("no device".to_string())));
    assert!(!guard_init(|| panic!("boom")));
    assert!(guard_init(|| Ok(())));
}

#[test]
fn silent_playback_moves_the_playhead_but_makes_no_request() {
    let clock = FakeClock::default();
    let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
    audio.play_slots(&compiled(), 0, 0, false);
    clock.advance(0.25);
    assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
    // Audition and stop are silent no-ops; the playhead keeps its own progress.
    audio.preview_note(36, 0);
    audio.preview_instrument(36, 0, 0);
    audio.stop_preview();
    assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 2 }));
    audio.stop();
    assert_eq!(audio.position(), None);
}

#[test]
fn turning_loop_off_through_the_system_handle_ends_at_the_pass_end() {
    let clock = FakeClock::default();
    let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
    audio.play_slots(&compiled(), 0, 0, true);
    // Into the second pass (60 ticks), one step in.
    clock.advance(0.625);
    assert_eq!(audio.position(), Some(StepPosition { slot: 0, step: 1 }));
    audio.set_looped(false);
    // The current pass finishes and the transport ends instead of looping.
    clock.advance(0.375);
    assert_eq!(audio.position(), None);
}

#[test]
fn silent_synced_mml_reports_elapsed_wrap_and_finite_ends() {
    let clock = FakeClock::default();
    let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
    let voices = vec!["T120 C16".to_owned()];
    audio.play_mml_synced(&voices, 1.0, 4.0, false);
    assert!(audio.mml_active());
    assert_eq!(audio.mml_elapsed(), Some(1.0));
    clock.advance(1.5);
    assert_eq!(audio.mml_elapsed(), Some(2.5));
    clock.advance(1.5);
    assert!(!audio.mml_active(), "one-shot ends at the finite total");
    assert_eq!(audio.mml_elapsed(), None);

    // Looping from a cursor offset wraps modulo total after the first pass.
    clock.advance(5.0);
    audio.play_mml_synced(&voices, 3.0, 4.0, true);
    assert_eq!(audio.mml_elapsed(), Some(3.0));
    clock.advance(1.5);
    assert_eq!(audio.mml_elapsed(), Some(0.5));
    audio.stop();
    assert!(!audio.mml_active());
}

#[test]
fn silent_raw_mml_totals_drive_one_shot_end_and_looped_or_unbounded_life() {
    let clock = FakeClock::default();
    let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
    let voices = vec!["T120 C4 D4".to_owned()];
    audio.play_mml_raw(&voices, Some(2.0), false);
    assert!(audio.mml_active());
    clock.advance(2.0);
    assert!(!audio.mml_active(), "finite one-shot ends at its total");
    audio.set_looped(true);
    assert!(
        !audio.mml_active(),
        "a finished raw one-shot is never resurrected"
    );

    // Looped finite and unbounded raw playback stay active until stopped.
    audio.play_mml_raw(&voices, Some(2.0), true);
    clock.advance(10.0);
    assert!(audio.mml_active());
    audio.play_mml_raw(&voices, None, false);
    clock.advance(100.0);
    assert!(audio.mml_active(), "unbounded text stays active");
    audio.stop();
    assert!(!audio.mml_active());

    // Raw loop toggle while active restarts from zero; a finished one-shot stays off.
    audio.play_mml_raw(&voices, Some(2.0), false);
    clock.advance(1.0);
    assert_eq!(audio.mml_elapsed(), Some(1.0));
    audio.set_looped(true);
    assert_eq!(
        audio.mml_elapsed(),
        Some(0.0),
        "raw toggle restarts from start"
    );
    clock.advance(3.0);
    assert!(audio.mml_active(), "looped raw stays active until stopped");
    audio.stop();
    assert!(!audio.mml_active());
}

#[test]
fn silent_synced_set_looped_applies_at_the_next_pass_boundary_and_ignores_finished() {
    let clock = FakeClock::default();
    let mut audio = AudioSystem::silent_with_clock(Box::new(clock.clone()));
    let voices = vec!["T120 C16".to_owned()];
    audio.play_mml_synced(&voices, 0.0, 4.0, true);
    clock.advance(5.0); // into the second pass, 1.0 s in
    assert_eq!(audio.mml_elapsed(), Some(1.0));
    audio.set_looped(false);
    clock.advance(2.5);
    assert_eq!(audio.mml_elapsed(), Some(3.5));
    clock.advance(0.5);
    assert!(!audio.mml_active(), "current pass finishes then stops");

    audio.set_looped(true);
    assert!(
        !audio.mml_active(),
        "finished one-shot is never resurrected"
    );

    audio.play_mml_synced(&voices, 0.0, 4.0, false);
    clock.advance(1.5);
    audio.set_looped(true);
    clock.advance(2.5);
    assert_eq!(audio.mml_elapsed(), Some(0.0), "one-shot loops at pass end");
}

#[test]
fn silent_audition_sfx_note_is_a_noop() {
    let mut audio = AudioSystem::silent();
    audio.audition_sfx_note(60, 3);
    audio.play_mml_synced(&["c4".into()], 0.0, 1.0, false);
    assert!(audio.mml_active());
}

#[test]
#[ignore = "initializes the real pyxel/SDL audio backend; run manually (cargo test -- --ignored)"]
fn pyxel_initializes_at_most_once_and_never_blocks_startup() {
    let first = init();
    assert!(matches!(
        first.state(),
        AudioState::Ready | AudioState::Unavailable
    ));
    // A second call must not initialize pyxel again; pyxel asserts on that.
    let second = init();
    assert_eq!(second.state(), AudioState::Unavailable);
}
