//! SFX playback preparation and audition tone selection tests.

use std::sync::PoisonError;

use pyxel::Sound;
use tempfile::TempDir;

use super::SfxService;

fn make_service(voices: &[&str]) -> (TempDir, SfxService) {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut service = SfxService::new(dir.path());
    for (index, text) in voices.iter().enumerate() {
        if index >= service.voice_count() {
            service.add_voice().unwrap();
        }
        service.set_voice_text(index, (*text).to_owned()).unwrap();
    }
    (dir, service)
}

fn make_synced(voices: &[&str]) -> (TempDir, SfxService) {
    let (dir, mut service) = make_service(voices);
    service.convert_to_grid().expect("voices convert");
    (dir, service)
}

fn total_seconds(text: &str) -> Option<f64> {
    let sound = Sound::new();
    let mut guard = sound.lock().unwrap_or_else(PoisonError::into_inner);
    guard.set_mml(text).expect("valid MML");
    guard.total_seconds().map(f64::from)
}

#[test]
fn synced_playback_pads_timed_voices_to_height_and_skips_eventless_voices() {
    let (_dir, service) = make_synced(&["c4 d4", "e4", "V50 @2"]);
    let playback = service.prepare_synced_playback(0).expect("playable");
    assert_eq!(playback.voices.len(), 2, "eventless state voice skipped");
    assert_eq!(playback.voices[0], "T120 C4 D4");
    assert_eq!(
        playback.voices[1], "T120 E4 R4",
        "short voice padded by exact rests"
    );
    let first_total = total_seconds(&playback.voices[0]).expect("finite");
    let second_total = total_seconds(&playback.voices[1]).expect("finite");
    assert!(
        (first_total - second_total).abs() < 1e-4,
        "padded duration parity"
    );
    assert!((playback.total_seconds - first_total).abs() < 1e-4);
    assert_eq!(playback.start_seconds, 0.0, "row 0 plays the whole SFX");

    let plan = service.timing_plan().expect("synced plan");
    let from_one = service.prepare_synced_playback(1).expect("playable");
    assert!((from_one.start_seconds - plan.row_start_seconds(1)).abs() < 1e-9);
    assert!(from_one.start_seconds > 0.0, "cursor row offset applied");
    let past_end = service.prepare_synced_playback(99).expect("clamped");
    assert!((past_end.start_seconds - plan.total_seconds()).abs() < 1e-9);
}

#[test]
fn play_preparation_refuses_documents_with_no_note_command() {
    for voices in [&[][..], &["r4"][..], &["V50 @2"][..], &["r4", "V50"][..]] {
        let (_dir, mut service) = make_service(voices);
        let raw_prep = service
            .prepare_raw_playback()
            .expect_err("note-less text is refused");
        assert_eq!(raw_prep.message(), "nothing to play");
        if service.grid_synced() {
            let synced_prep = service
                .prepare_synced_playback(0)
                .expect_err("empty synced grid is refused");
            assert_eq!(synced_prep.message(), "nothing to play");
        } else {
            service.convert_to_grid().unwrap();
            let converted = service
                .prepare_synced_playback(0)
                .expect_err("converted note-less grid is refused");
            assert_eq!(converted.message(), "nothing to play");
        }
    }
}

#[test]
fn raw_playback_keeps_nonempty_voices_unpadded_and_derives_optional_total() {
    let (_dir, service) = make_service(&["c4", "zzz", "V50"]);
    let err = service.prepare_raw_playback().expect_err("invalid voice");
    assert!(matches!(err, super::SfxError::Validation { voice: 2, .. }));

    let (_dir, service) = make_service(&[" c4\n", "V50", "   "]);
    let playback = service.prepare_raw_playback().expect("valid raw playback");
    assert_eq!(playback.voices, vec![" c4\n".to_owned(), "V50".to_owned()]);
    let expected = total_seconds(" c4\n")
        .unwrap()
        .max(total_seconds("V50").unwrap());
    let total = playback.total_seconds.expect("all finite");
    assert!((total - expected).abs() < 1e-4);

    let (_dir, service) = make_service(&["c4", "[d4]0"]);
    let playback = service
        .prepare_raw_playback()
        .expect("infinite repeat text");
    assert_eq!(
        playback.total_seconds, None,
        "unbounded when any voice repeats"
    );
    assert_eq!(playback.voices, vec!["c4".to_owned(), "[d4]0".to_owned()]);
}

#[test]
fn audition_tone_uses_cursor_row_in_grid_and_first_note_in_text() {
    let (_dir, service) = make_synced(&["@2 c4 @5 d4"]);
    assert_eq!(service.audition_tone(0, 0), 2);
    assert_eq!(service.audition_tone(0, 1), 5);
    assert_eq!(
        service.audition_tone(1, 0),
        0,
        "missing voice falls back to 0"
    );

    let (_dir, service) = make_service(&["@4 V50 @7 c4 @9 d4"]);
    assert_eq!(
        service.audition_tone(0, 0),
        7,
        "last @ before the first Note, ignoring later @"
    );
    assert_eq!(
        service.audition_tone(0, 9),
        7,
        "text mode ignores cursor row"
    );

    let (_dir, service) = make_service(&["@3 V50"]);
    assert_eq!(service.audition_tone(0, 0), 0, "note-less text");
    let (_dir, service) = make_service(&["c4 zzz"]);
    assert_eq!(service.audition_tone(0, 0), 0, "invalid text");
    let (_dir, service) = make_service(&["@5 [c4] @8 d4"]);
    assert_eq!(service.audition_tone(0, 0), 5, "first note inside a repeat");
}

#[test]
fn sounding_pitch_applies_the_latest_k_transpose_before_the_row() {
    let (_dir, service) = make_synced(&["K2 c4 d4"]);
    let row0 = service.sounding_pitch_at_row(0, 0).expect("row 0 note");
    assert_eq!(row0, 60 + 2, "K transposes the sounding pitch");
    let row1 = service.sounding_pitch_at_row(0, 1).expect("row 1 note");
    assert_eq!(row1, 62 + 2);
    assert_eq!(service.sounding_pitch_at_row(1, 0), None, "no such voice");

    let (_dir, mut service) = make_synced(&["c4"]);
    service
        .set_grid_command(0, 0, "K2147483647")
        .expect("max K accepted");
    assert_eq!(
        service.sounding_pitch_at_row(0, 0),
        Some(i32::MAX),
        "huge transposition saturates instead of overflowing"
    );
}
