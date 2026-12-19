//! SFX grid cell edits, trim, eventless voices, regeneration and grid undo tests.

use super::{GridCell, SfxService};
use crate::sfx::mml::command::MmlCommand;
use crate::sfx::mml::parse::parse_mml;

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

fn note_durations(text: &str) -> Vec<(u32, u32)> {
    parse_mml(text)
        .expect("valid regenerated MML")
        .into_iter()
        .filter_map(|command| match command {
            MmlCommand::Note {
                midi_note,
                duration_ticks,
            } => Some((midi_note, duration_ticks)),
            _ => None,
        })
        .collect()
}

#[test]
fn cell_edits_extend_voice_length_and_backspace_or_hold_semantics() {
    let (_directory, mut service) = converted(&["c4"]);
    assert!(!service.set_grid_cell(0, 0, GridCell::Note(60)).unwrap());
    assert!(service.set_grid_cell(0, 2, GridCell::Rest).unwrap());
    assert_eq!(service.grid_timed_rows(), 3);
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Rest));
    assert_eq!(service.voice(0), Some("T120 C2 R4"));

    let (_directory, mut service) = converted(&["c4"]);
    assert!(service.set_grid_cell(0, 1, GridCell::Hold).unwrap());
    assert_eq!(service.grid_timed_rows(), 2);
    assert_eq!(service.voice(0), Some("T120 C2"));

    let (_directory, mut service) = converted(&["c4 d4"]);
    assert!(service.set_grid_cell(0, 0, GridCell::Hold).unwrap());
    assert_eq!(service.voice(0), Some("T120 R4 D4"));

    let (_directory, mut service) = converted(&["c4"]);
    service.set_grid_cell(0, 1, GridCell::Note(62)).unwrap();
    service.set_grid_cell(0, 1, GridCell::Note(64)).unwrap();
    assert_eq!(service.voice(0), Some("T120 C4 E4"));
}

#[test]
fn trim_only_shortens_and_keeps_tail() {
    let (_directory, mut service) = converted(&["c4 d4 e4 f4"]);
    assert!(!service.trim_grid_voice(0, 3).unwrap());
    assert!(!service.trim_grid_voice(0, 10).unwrap());
    assert_eq!(service.grid_timed_rows(), 4);
    assert!(service.trim_grid_voice(0, 2).unwrap());
    assert_eq!(service.grid_timed_rows(), 3);
    assert_eq!(service.voice(0), Some("T120 C4 D4 E4"));

    let (_directory, mut service) = converted(&["c4 V50 d4 V60 e4 @2"]);
    assert_eq!(service.grid_tail(0), Some("@2"));
    assert!(service.trim_grid_voice(0, 1).unwrap());
    assert_eq!(service.grid_timed_rows(), 2);
    assert_eq!(service.grid_command(0, 1), Some("V50"));
    assert_eq!(service.grid_tail(0), Some("@2"));
    assert_eq!(service.voice(0), Some("T120 C4 V50 D4 @2"));

    let (_directory, mut service) = converted(&["V50"]);
    assert!(!service.trim_grid_voice(0, 0).unwrap());
}

#[test]
fn eventless_voices_have_no_timed_rows_or_height() {
    let (_directory, mut service) = converted(&["c4 d4", "V50"]);
    assert_eq!(service.grid_timed_rows(), 2);
    assert_eq!(service.grid_voice_timed(1), Some(false));
    assert_eq!(service.grid_cell(1, 0), None);
    assert!(!service.set_grid_cell(1, 0, GridCell::Hold).unwrap());
    assert_eq!(service.voice(1), Some("V50"));

    service.set_grid_cell(1, 1, GridCell::Rest).unwrap();
    assert_eq!(
        service.grid_timed_rows(),
        2,
        "voice 1 length <= voice 0 height"
    );
    assert_eq!(service.grid_cell(1, 0), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(1, 1), Some(GridCell::Rest));
    assert_eq!(service.grid_command(1, 0), Some("V50"));
    assert_eq!(service.voice(1), Some("T120 V50 R4 R4"));
}

#[test]
fn manual_text_edits_mark_grid_stale_and_convert_refusal_keeps_it_stale() {
    let (_directory, mut service) = converted(&["c4 d4"]);
    service.set_voice_text(0, "c4 d4 e4".into()).unwrap();
    assert!(!service.grid_synced());
    assert_eq!(service.grid_resolution(), None);
    let error = service.set_grid_cell(0, 0, GridCell::Rest).unwrap_err();
    assert!(error.message().contains("Convert"), "{error:?}");
    assert!(service.trim_grid_voice(0, 0).is_err());
    service.convert_to_grid().unwrap();
    assert_eq!(service.grid_resolution(), Some(4));
    assert_eq!(service.grid_timed_rows(), 3);

    service.set_voice_text(0, "[c4]".into()).unwrap();
    assert!(service.convert_to_grid().is_err());
    assert!(!service.grid_synced());
    assert_eq!(service.grid_resolution(), None);
    assert!(service.set_grid_cell(0, 0, GridCell::Rest).is_err());
}

#[test]
fn grid_mutations_undo_redo_atomically_with_regenerated_mml() {
    let (_directory, mut service) = converted(&["c4"]);
    service.save_as("Saved", true).unwrap();
    assert!(!service.is_dirty());
    service.set_grid_cell(0, 0, GridCell::Rest).unwrap();
    assert!(service.is_dirty());
    assert_eq!(service.voice(0), Some("T120 R4"));
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Rest));
    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4"));
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert!(service.grid_synced());
    assert!(!service.is_dirty(), "undo restores saved content");
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("T120 R4"));
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Rest));

    // Voice add/remove are atomic with the grid columns.
    let (_directory, mut service) = service_with(&["c4", "d4"]);
    service.convert_to_grid().unwrap();
    assert!(service.remove_voice(0).unwrap() == 0);
    assert_eq!(service.voice_count(), 1);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(62)));
    service.undo().unwrap();
    assert_eq!(service.voice_count(), 2);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(1, 0), Some(GridCell::Note(62)));
    service.redo().unwrap();
    assert_eq!(service.voice_count(), 1);
    assert_eq!(service.voice(0), Some("d4"));

    // New/Open reset history and grid state.
    let (_directory, mut service) = converted(&["c4"]);
    service.set_grid_cell(0, 0, GridCell::Rest).unwrap();
    service.new_document();
    assert!(service.grid_synced());
    assert_eq!(service.grid_resolution_label().as_deref(), Some("1/16"));
    assert_eq!(service.grid_timed_rows(), 0);
    assert!(service.undo().is_err());

    let (_directory, mut service) = converted(&["c4"]);
    service.set_grid_cell(0, 0, GridCell::Rest).unwrap();
    service.save_as("Stale", true).unwrap();
    service.open_into("Stale").unwrap();
    assert!(!service.grid_synced());
    assert_eq!(service.grid_resolution_label(), None);
    assert_eq!(service.grid_timed_rows(), 0);
    assert_eq!(service.voice(0), Some("T120 R4"));
    assert!(service.undo().is_err());
}

#[test]
fn regeneration_uses_exact_duration_tokens_dots_and_ampersand_extensions() {
    let (_directory, mut service) = converted(&["c24"]);
    assert_eq!(service.grid_resolution(), Some(24));
    service.set_grid_cell(0, 4, GridCell::Rest).unwrap();
    assert_eq!(service.voice(0), Some("T120 C6 R24"));
    let mut reparse = service_with(&[service.voice(0).unwrap()]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_timed_rows(), 5);
    assert_eq!(reparse.grid_cell(0, 4), Some(GridCell::Rest));

    let (_directory, mut service) = converted(&["c24"]);
    service.set_grid_cell(0, 4, GridCell::Hold).unwrap();
    let text = service.voice(0).unwrap();
    assert_eq!(text, "T120 C8.&48");
    assert_eq!(note_durations(text), [(60, 40)]);

    let (_directory, mut service) = converted(&["c16 c8."]);
    assert_eq!(service.grid_resolution(), Some(16));
    service.set_grid_cell(0, 1, GridCell::Note(62)).unwrap();
    let text = service.voice(0).unwrap();
    assert!(text.contains("D8."), "{text}");
    assert_eq!(note_durations(text), [(60, 12), (62, 36)]);
}

#[test]
fn extending_a_timed_voice_materializes_its_tail_at_the_old_end_boundary() {
    let (_directory, mut service) = converted(&["c4 @2"]);
    assert_eq!(service.grid_tail(0), Some("@2"));
    assert!(service.set_grid_cell(0, 1, GridCell::Note(62)).unwrap());
    assert_eq!(service.grid_tail(0), Some(""));
    assert_eq!(service.grid_command(0, 1), Some("@2"));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(62)));
    assert_eq!(service.voice(0), Some("T120 C4 @2 D4"));
    let mut reparse = service_with(&[service.voice(0).unwrap()]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_command(0, 1), Some("@2"));
    assert_eq!(reparse.grid_tail(0), Some(""));
}
