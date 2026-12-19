//! SFX command-cell, tail, ordering and multi-voice tempo-rejection tests at
//! the service seam.

use super::{GridCell, SfxError, SfxService};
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
fn command_cells_accept_state_commands_verbatim_and_reject_events_length_and_repeats() {
    let (_directory, mut service) = converted(&["c4 d4"]);
    let snippet = "@1 V90 Q50 K-2 Y25 @ENV1{127,10,64} @VIB1{24,12,100} @GLI1{*,*}";
    assert!(service.set_grid_command(0, 0, snippet).unwrap());
    assert_eq!(service.grid_command(0, 0), Some(snippet));
    let text = service.voice(0).unwrap();
    assert!(text.starts_with("T120 "), "{text}");
    assert!(text.contains(snippet), "{text}");
    assert!(text.contains("C4") && text.contains("D4"), "{text}");
    let mut reparse = service_with(&[text]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_command(0, 0), Some(snippet));

    // Octave state commands are accepted verbatim and resolved on conversion.
    let (_directory, mut octave) = converted(&["c4 d4"]);
    assert!(octave.set_grid_command(0, 0, "O5 <").unwrap());
    assert_eq!(octave.grid_command(0, 0), Some("O5 <"));
    assert!(octave.voice(0).unwrap().contains("O5 <"));
    assert!(octave.validate().is_ok());

    let bad = [
        ("c4", "notes"),
        ("r4", "rests"),
        ("[c4]2", "repeats"),
        ("]2", "repeats"),
        ("L8", "L timing"),
        ("V128", "MML:"),
        ("Q101", "MML:"),
        ("@VIB1{24}", "MML:"),
    ];
    for (bad_snippet, needle) in bad {
        let error = service
            .set_grid_command(0, 0, bad_snippet)
            .expect_err("invalid snippet rejected");
        assert!(
            error.message().contains(needle),
            "{bad_snippet:?}: {error:?}"
        );
        assert_eq!(service.grid_command(0, 0), Some(snippet), "previous kept");
        assert!(service.voice(0).unwrap().contains(snippet));
    }

    assert!(service.set_grid_command(0, 0, "  ").unwrap());
    assert_eq!(service.grid_command(0, 0), Some(""));
    assert_eq!(service.voice(0), Some("T120 C4 D4"));
}

#[test]
fn hold_commands_rearticulate_and_silence_commands_split_rests() {
    let (_directory, mut service) = converted(&["c4"]);
    service.set_grid_cell(0, 1, GridCell::Hold).unwrap();
    assert_eq!(service.voice(0), Some("T120 C2"));
    assert!(service.set_grid_command(0, 1, "V50").unwrap());
    assert_eq!(service.voice(0), Some("T120 C4 V50 C4"));
    assert_eq!(
        note_durations(service.voice(0).unwrap()),
        [(60, 48), (60, 48)]
    );

    let (_directory, mut service) = converted(&["r2 d4"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Rest));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(62)));
    assert!(service.set_grid_command(0, 1, "V50").unwrap());
    assert_eq!(service.voice(0), Some("T120 R4 V50 R4 D4"));
}

#[test]
fn converted_source_commands_stay_at_event_boundaries_without_splits() {
    let (_directory, mut service) = converted(&["c4 V50 d4"]);
    assert_eq!(service.grid_resolution(), Some(4));
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(62)));
    assert_eq!(service.grid_command(0, 0), Some(""));
    assert_eq!(service.grid_command(0, 1), Some("V50"));
    service.set_grid_cell(0, 0, GridCell::Rest).unwrap();
    assert_eq!(service.voice(0), Some("T120 R4 V50 D4"));
}

#[test]
fn tail_and_eventless_tail_edits_are_ordered_and_undoable() {
    let (_directory, mut service) = converted(&["c4 @2"]);
    assert_eq!(service.grid_tail(0), Some("@2"));
    assert!(service.set_grid_tail(0, "V50 @2").unwrap());
    assert_eq!(service.grid_tail(0), Some("V50 @2"));
    assert_eq!(service.voice(0), Some("T120 C4 V50 @2"));
    assert!(!service.set_grid_tail(0, "V50 @2").unwrap());
    assert!(service.set_grid_command(0, 1, "@3").unwrap());
    assert_eq!(service.grid_tail(0), Some("@3"));
    assert_eq!(service.voice(0), Some("T120 C4 @3"));
    service.undo().unwrap();
    assert_eq!(service.grid_tail(0), Some("V50 @2"));
    assert_eq!(service.voice(0), Some("T120 C4 V50 @2"));
    service.undo().unwrap();
    assert_eq!(service.grid_tail(0), Some("@2"));
    assert_eq!(service.voice(0), Some("c4 @2"));

    let (_directory, mut service) = converted(&["V50"]);
    assert_eq!(service.grid_tail(0), Some("V50"));
    assert!(service.set_grid_tail(0, "V50 @2").unwrap());
    assert_eq!(service.grid_tail(0), Some("V50 @2"));
    assert_eq!(service.voice(0), Some("T120 V50 @2"));
    assert!(service.set_grid_command(0, 0, "@3").unwrap());
    assert_eq!(service.grid_tail(0), Some("@3"));
    assert_eq!(service.voice(0), Some("T120 @3"));
}

#[test]
fn multi_voice_command_cells_reject_tempo_but_allow_other_state_commands() {
    let (_directory, mut service) = converted(&["c4", "d4"]);
    for snippet in ["T140", "V50 T140"] {
        let error = service
            .set_grid_command(0, 0, snippet)
            .expect_err("T rejected in multi-voice");
        assert!(
            error.message().contains("tempo") || error.message().contains('T'),
            "{error:?}"
        );
    }
    let error = service
        .set_grid_tail(0, "T140")
        .expect_err("tail T rejected in multi-voice");
    assert!(error.message().contains("tempo"), "{error:?}");
    assert_eq!(service.grid_tempo_at(0, 0), Some(120));

    assert!(service.set_grid_command(0, 0, "V50 @2").unwrap());
    assert_eq!(service.voice(0), Some("T120 V50 @2 C4"));
    assert_eq!(service.voice(1), Some("T120 D4"));

    let (_directory, mut service) = converted(&["c4"]);
    let error = service
        .set_grid_command(0, 2, "V50")
        .expect_err("no cell beyond voice end");
    assert!(error.message().contains("tail"), "{error:?}");
    assert!(service.set_grid_command(0, 1, "T140").unwrap());
    assert_eq!(service.grid_tail(0), Some("T140"));
    assert!(service.set_grid_command(0, 0, "V50").unwrap());
}

#[test]
fn command_edits_are_atomic_history_steps_and_keep_grid_synced() {
    let (_directory, mut service) = converted(&["c4 d4"]);
    service.save_as("Commands", true).unwrap();
    assert!(!service.is_dirty());
    assert!(service.set_grid_command(0, 0, "V50").unwrap());
    assert_eq!(service.voice(0), Some("T120 V50 C4 D4"));
    assert!(service.grid_synced());
    assert_eq!(service.grid_command(0, 0), Some("V50"));
    assert!(service.is_dirty());

    service.undo().unwrap();
    assert_eq!(service.voice(0), Some("c4 d4"));
    assert_eq!(service.grid_command(0, 0), Some(""));
    assert!(!service.is_dirty(), "undo restores saved snapshot");
    service.redo().unwrap();
    assert_eq!(service.voice(0), Some("T120 V50 C4 D4"));
    assert_eq!(service.grid_command(0, 0), Some("V50"));

    let (_directory, mut service) = converted(&["c4"]);
    service.set_voice_text(0, "c4 d4".into()).unwrap();
    let error = service
        .set_grid_command(0, 0, "V50")
        .expect_err("stale grid refuses command edit");
    assert!(matches!(error, SfxError::Grid { .. }));
    assert!(error.message().contains("Convert"));
}
