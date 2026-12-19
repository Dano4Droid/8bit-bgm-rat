//! SFX effective/shared tempo, tempo normalization editing, carrier
//! regeneration, and exact timing-plan tests at the service seam.

use super::{GridCell, SfxService, SharedTempo};

fn workspace() -> tempfile::TempDir {
    tempfile::tempdir().expect("temp dir")
}

fn service_with(voices: &[&str]) -> (tempfile::TempDir, SfxService) {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.set_voice_text(0, voices[0].to_owned()).unwrap();
    for (index, text) in voices.iter().enumerate().skip(1) {
        service.add_voice().unwrap();
        service.set_voice_text(index, (*text).to_owned()).unwrap();
    }
    (directory, service)
}

fn converted(voices: &[&str]) -> (tempfile::TempDir, SfxService) {
    let (directory, mut service) = service_with(voices);
    service.convert_to_grid().expect("converts");
    (directory, service)
}

#[test]
fn effective_start_tempo_uses_last_leading_t_and_eventless_last_t() {
    let cases: &[(&[&str], SharedTempo)] = &[
        (&["c4", ""], SharedTempo::Agreed(120)),
        (&["T140 c4", ""], SharedTempo::Agreed(140)),
        (&["T140 T100 c4"], SharedTempo::Agreed(100)),
        (&["T140 V50 T100 @2"], SharedTempo::Agreed(100)),
        (&["T140 c4", "T140 V50"], SharedTempo::Agreed(140)),
        (&["T140 c4", "T130 d4"], SharedTempo::Mixed),
        (&["T140", "T130 c4"], SharedTempo::Mixed),
        (&["c4 zzz"], SharedTempo::Invalid),
        (&["T140 c4", "d4 zzz"], SharedTempo::Invalid),
        (&["", "   "], SharedTempo::Agreed(120)),
    ];
    for (voices, expected) in cases {
        let (_directory, service) = service_with(voices);
        assert_eq!(service.shared_tempo_state(), *expected, "voices {voices:?}");
    }
    let (_directory, service) = service_with(&["T140 c4", ""]);
    assert_eq!(service.tempo_label(), "140");
    let (_directory, service) = service_with(&["T140 c4", "d4"]);
    assert_eq!(service.tempo_label(), "mixed");
    let (_directory, service) = service_with(&["c4 zzz"]);
    assert_eq!(service.tempo_label(), "-");
    let directory = workspace();
    assert_eq!(
        SfxService::new(directory.path()).shared_tempo_state(),
        SharedTempo::Agreed(120)
    );
}

#[test]
fn stale_status_tempo_uses_shared_mixed_or_invalid_labels_while_synced_uses_rows() {
    let (_directory, service) = service_with(&["T140 c4", ""]);
    assert_eq!(service.status_tempo_label(0, 0), "140");
    let (_directory, service) = service_with(&["T140 c4", "d4"]);
    assert_eq!(service.status_tempo_label(0, 0), "mixed");
    let (_directory, service) = service_with(&["c4 zzz"]);
    assert_eq!(service.status_tempo_label(0, 0), "-");
    assert_eq!(service.timing_plan(), None);
    assert_eq!(service.row_to_seconds(0), None);
    assert_eq!(service.seconds_to_row(0.0), None);

    let (_directory, mut service) = converted(&["c4 d4"]);
    assert_eq!(service.status_tempo_label(0, 0), "120");
    service.set_grid_command(0, 0, "T90").unwrap();
    service.set_grid_command(0, 1, "T180").unwrap();
    assert_eq!(service.status_tempo_label(0, 0), "90");
    assert_eq!(service.status_tempo_label(0, 1), "180");
}

#[test]
fn tempo_editor_normalizes_leading_t_and_leaves_post_event_commands_untouched() {
    let (_directory, mut service) =
        service_with(&["T140 V50 T120 c4 T110 d4", "T140 e4 T130 f4", ""]);
    assert!(!service.grid_synced());
    assert!(service.set_shared_tempo(90).unwrap());
    assert_eq!(service.voice(0), Some("T90 V50 c4 T110 d4"));
    assert_eq!(service.voice(1), Some("T90 e4 T130 f4"));
    assert_eq!(service.voice(2), Some(""));
    assert!(!service.grid_synced(), "stale tempo edit keeps grid stale");
    assert!(service.is_dirty());

    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("T140 V50 T120 c4 T110 d4"));
    assert_eq!(service.voice(1), Some("T140 e4 T130 f4"));
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("T90 V50 c4 T110 d4"));

    let (_directory, mut service) = service_with(&["c4 zzz"]);
    let error = service.set_shared_tempo(100).expect_err("invalid refused");
    assert!(error.message().contains("MML:"), "{error:?}");
    assert_eq!(service.voice(0), Some("c4 zzz"));
}

#[test]
fn tempo_editor_updates_synced_grid_timing_and_rejects_zero() {
    let (_directory, mut service) = converted(&["c4 d4"]);
    assert!(service.grid_synced());
    assert!(service.set_shared_tempo(60).unwrap());
    assert_eq!(service.voice(0), Some("T60 c4 d4"));
    assert_eq!(service.shared_tempo(), 60);
    assert!(service.grid_synced());
    let plan = service.timing_plan().expect("synced plan");
    assert_eq!(plan.tempo_at_row(0), 60);
    assert_eq!(plan.tempo_at_row(1), 60);
    let cpt_60 = 37287.0;
    let row = 48.0 * cpt_60 / 1_789_773.0;
    assert!((plan.row_start_seconds(1) - row).abs() < 1e-12);
    assert!((plan.total_seconds() - row * 2.0).abs() < 1e-12);

    let before = service.voice(0).unwrap().to_owned();
    assert!(!service.set_shared_tempo(60).unwrap(), "same tempo no-op");
    assert_eq!(service.voice(0), Some(before.as_str()));
    assert!(service.set_shared_tempo(0).is_err());
    assert_eq!(service.voice(0), Some(before.as_str()));
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4 d4"));
    assert_eq!(service.shared_tempo(), 120);
}

#[test]
fn all_empty_tempo_persists_through_save_reload_regenerate_and_add_voice() {
    let directory = workspace();
    let mut service = SfxService::new(directory.path());
    service.add_voice().unwrap();
    assert!(service.set_shared_tempo(150).unwrap());
    assert_eq!(service.voice(0), Some("T150"));
    assert_eq!(service.voice(1), Some(""));
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(150));
    assert!(service.grid_synced());
    assert_eq!(service.timing_plan().unwrap().rows(), 0);

    service.save_as("Carrier", true).unwrap();
    let mut reopened = SfxService::open(directory.path(), "Carrier").unwrap();
    assert_eq!(reopened.shared_tempo_state(), SharedTempo::Agreed(150));
    reopened.add_voice().unwrap();
    assert_eq!(reopened.shared_tempo_state(), SharedTempo::Agreed(150));
    assert_eq!(reopened.tempo_label(), "150");
    reopened.convert_to_grid().unwrap();
    assert_eq!(reopened.shared_tempo(), 150);
    assert_eq!(reopened.grid_tempo_at(0, 0), Some(150));
    assert_eq!(reopened.voice(0), Some("T150"));

    reopened.add_voice().unwrap();
    reopened
        .set_grid_cell(2, 0, GridCell::Note(60))
        .expect("grid cell edit regenerates");
    assert_eq!(reopened.voice(0), Some(""));
    assert_eq!(reopened.voice(1), Some(""));
    assert_eq!(reopened.voice(2), Some("T150 C16"));
    assert_eq!(reopened.shared_tempo_state(), SharedTempo::Agreed(150));
}

#[test]
fn single_voice_row_tempos_normalize_at_row_zero_and_drive_timing_later() {
    let (_directory, mut service) = converted(&["c4 d4"]);
    assert_eq!(service.grid_command(0, 0), Some(""));
    assert!(service.set_grid_command(0, 0, "T90 V50").unwrap());
    assert_eq!(service.grid_tempo_at(0, 0), Some(90));
    assert_eq!(service.grid_command(0, 0), Some("V50"));
    assert_eq!(service.voice(0), Some("T90 V50 C4 D4"));
    assert_eq!(service.status_tempo_label(0, 0), "90");

    assert!(service.set_grid_command(0, 1, "T180").unwrap());
    assert_eq!(service.grid_command(0, 1), Some("T180"));
    assert_eq!(service.voice(0), Some("T90 V50 C4 T180 D4"));
    assert!(service.grid_synced());

    let plan = service.timing_plan().unwrap();
    assert_eq!(plan.rows(), 2);
    let cpt_90 = 24858.0;
    let cpt_180 = 12429.0;
    let row_ticks = 48.0;
    let row0 = row_ticks * cpt_90 / 1_789_773.0;
    let row1 = row_ticks * cpt_180 / 1_789_773.0;
    assert_eq!(plan.tempo_at_row(0), 90);
    assert_eq!(plan.tempo_at_row(1), 180);
    assert!((plan.row_start_seconds(0) - 0.0).abs() < 1e-12);
    assert!((plan.row_end_seconds(0) - row0).abs() < 1e-12);
    assert!((plan.row_start_seconds(1) - row0).abs() < 1e-12);
    assert!((plan.row_end_seconds(1) - (row0 + row1)).abs() < 1e-12);
    assert!((plan.total_seconds() - (row0 + row1)).abs() < 1e-12);
    assert_eq!(plan.seconds_to_row(0.0), 0);
    assert_eq!(plan.seconds_to_row(row0 * 0.5), 0);
    assert_eq!(plan.seconds_to_row(row0 + row1 * 0.1), 1);
    assert_eq!(plan.seconds_to_row(row0 + row1 + 5.0), 1);
    assert!((service.row_to_seconds(1).unwrap() - row0).abs() < 1e-12);
    assert_eq!(service.seconds_to_row(row0 + 0.001), Some(1));

    // Pyxel's own total_seconds agrees with the piecewise plan total.
    let sound = pyxel::Sound::new();
    let mut sound = sound.lock().unwrap();
    sound.set_mml(service.voice(0).unwrap()).unwrap();
    let pyxel_total = f64::from(sound.total_seconds().unwrap());
    assert!((plan.total_seconds() - pyxel_total).abs() < 1e-5);

    service.undo().unwrap();
    assert_eq!(service.grid_command(0, 1), Some(""));
    assert_eq!(service.voice(0), Some("T90 V50 C4 D4"));
    service.undo().unwrap();
    assert_eq!(service.grid_tempo_at(0, 0), Some(120));
    assert_eq!(service.voice(0), Some("c4 d4"));
}

#[test]
fn eventless_single_voice_tail_tempo_normalizes_into_shared_start() {
    let (_directory, mut service) = converted(&["V50"]);
    assert_eq!(service.shared_tempo(), 120);
    assert!(service.set_grid_tail(0, "T140 V50").unwrap());
    assert_eq!(service.grid_tempo_at(0, 0), Some(140));
    assert_eq!(service.grid_tail(0), Some("V50"));
    assert_eq!(service.voice(0), Some("T140 V50"));
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));
}

#[test]
fn regeneration_lifts_tempo_and_clears_t_only_carrier_when_another_voice_outputs() {
    let (_directory, mut service) = service_with(&["T140", "T140 c4"]);
    service.convert_to_grid().unwrap();
    assert_eq!(service.grid_voice_timed(0), Some(false));
    assert_eq!(service.grid_voice_timed(1), Some(true));
    assert_eq!(service.shared_tempo(), 140);
    service.set_grid_cell(1, 0, GridCell::Rest).unwrap();
    assert_eq!(service.voice(0), Some(""), "T-only carrier empties");
    assert_eq!(service.voice(1), Some("T140 R4"));
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));

    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("T140"));
    assert_eq!(service.voice(1), Some("T140 c4"));
}

#[test]
fn add_voice_on_non_120_tempo_ignores_empty_voice_and_regenerates_with_shared_t() {
    let (_directory, mut service) = converted(&["T140 c4"]);
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));
    let added = service.add_voice().unwrap();
    assert_eq!(added, 1);
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));
    assert_eq!(service.tempo_label(), "140");
    assert_eq!(service.status_tempo_label(1, 0), "140");
    assert!(service.grid_synced());

    service.set_grid_cell(1, 0, GridCell::Note(64)).unwrap();
    assert_eq!(service.voice(0), Some("T140 C4"));
    assert_eq!(service.voice(1), Some("T140 E4"));
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));
}

#[test]
fn removing_the_only_content_voice_keeps_synced_tempo_consistent_at_120() {
    let (_directory, mut service) = service_with(&["", "T140 c4"]);
    service.convert_to_grid().unwrap();
    assert_eq!(service.shared_tempo(), 140);
    service.remove_voice(1).unwrap();
    assert_eq!(service.voice_count(), 1);
    assert_eq!(service.voice(0), Some(""));
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(120));
    assert_eq!(service.tempo_label(), "120");
    assert_eq!(service.status_tempo_label(0, 0), "120");
    assert_eq!(service.grid_tempo_at(0, 0), Some(120));
    service.undo().unwrap();
    assert_eq!(service.shared_tempo_state(), SharedTempo::Agreed(140));
    assert_eq!(service.status_tempo_label(1, 0), "140");
}

#[test]
fn conversion_refuses_multi_voice_divergence_but_ignores_empty_voices() {
    let (_directory, mut service) = service_with(&["T140 c4", ""]);
    service.convert_to_grid().expect("empty voice ignored");
    assert_eq!(service.shared_tempo(), 140);
    assert_eq!(service.grid_voice_timed(1), Some(false));

    let (_directory, mut service) = service_with(&["T140 c4", "T130 d4"]);
    let error = service
        .convert_to_grid()
        .expect_err("divergent start tempos");
    assert!(error.message().contains("tempo"), "{error:?}");
    assert!(!service.grid_synced());

    let (_directory, mut service) = service_with(&["c4 T140 d4", "e4"]);
    let error = service.convert_to_grid().expect_err("post-event tempo");
    assert!(error.message().contains("post-event"), "{error:?}");
}
