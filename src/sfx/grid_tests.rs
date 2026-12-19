//! SFX conversion, resolution, tempo and state-command tests.

use super::{GridCell, SfxError, SfxService};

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

fn conversion_reasons(error: SfxError) -> Vec<(usize, String)> {
    match error {
        SfxError::Conversion { reasons, .. } => reasons
            .into_iter()
            .map(|reason| (reason.voice, reason.message))
            .collect(),
        other => panic!("expected conversion refusal, got {other:?}"),
    }
}

#[test]
fn basic_conversion_derives_exact_cells_and_resolution() {
    let (_directory, service) = converted(&["c4 d4"]);
    assert_eq!(service.grid_resolution(), Some(4));
    assert_eq!(service.grid_resolution_label().as_deref(), Some("1/4"));
    assert_eq!(service.grid_timed_rows(), 2);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(62)));
    assert_eq!(service.grid_cell(0, 2), None);
    assert_eq!(service.grid_command(0, 0), Some(""));

    let (_directory, service) = converted(&["c4 c8"]);
    assert_eq!(service.grid_resolution(), Some(8));
    assert_eq!(service.grid_timed_rows(), 3);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(60)));

    let (_directory, service) = converted(&["r4 c4"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Rest));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(60)));

    let directory = workspace();
    let service = SfxService::new(directory.path());
    assert_eq!(service.grid_resolution_label().as_deref(), Some("1/16"));
    assert_eq!(service.grid_timed_rows(), 0);
    assert_eq!(service.grid_display_rows(), 1);
    assert!(service.grid_synced());
}

#[test]
fn resolution_gcd_examples() {
    let (_directory, service) = converted(&["c24"]);
    assert_eq!(service.grid_resolution(), Some(24));
    let (_directory, service) = converted(&["c192"]);
    assert_eq!(service.grid_resolution(), Some(192));
    let (_directory, service) = converted(&["c8."]);
    assert_eq!(service.grid_resolution(), Some(16));
    let (_directory, service) = converted(&["c4 d4"]);
    assert_eq!(service.grid_resolution(), Some(4));
}

#[test]
fn positive_repeats_expand_and_infinite_repeats_refuse_whole_conversion() {
    let (_directory, service) = converted(&["[c4 d4]2"]);
    assert_eq!(service.grid_timed_rows(), 4);
    let cells: Vec<GridCell> = (0..4)
        .map(|row| service.grid_cell(0, row).unwrap())
        .collect();
    assert_eq!(
        cells,
        [
            GridCell::Note(60),
            GridCell::Note(62),
            GridCell::Note(60),
            GridCell::Note(62)
        ]
    );

    let (_directory, service) = converted(&["[[c4 d4]2 e4]2"]);
    assert_eq!(service.grid_timed_rows(), 10);

    let (_directory, service) = converted(&["[V50]1000001 c4"]);
    assert_eq!(service.grid_timed_rows(), 1);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_command(0, 0), Some("V50"));

    let (_directory, service) = converted(&["[T140]1000001 c4"]);
    assert_eq!(service.shared_tempo(), 140);

    for text in ["[c4]", "[c4]0", "[c4&]0 c4"] {
        let (_directory, mut service) = service_with(&[text]);
        service
            .convert_to_grid()
            .expect_err("infinite repeat refused");
        assert!(!service.grid_synced());
        assert_eq!(service.grid_resolution(), None);
    }

    let (_directory, mut service) = service_with(&["[c4]", "d4"]);
    let reasons = conversion_reasons(service.convert_to_grid().unwrap_err());
    assert!(
        reasons
            .iter()
            .any(|(voice, message)| *voice == 1 && message.contains("infinite"))
    );
    assert_eq!(service.grid_timed_rows(), 0, "no partial grid conversion");
    assert!(!service.grid_synced());
}

#[test]
fn dots_lengths_ties_and_legato_gates_convert_exactly() {
    let (_directory, service) = converted(&["L8 c d c4."]);
    assert_eq!(service.grid_resolution(), Some(8));
    assert_eq!(service.grid_timed_rows(), 5);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(62)));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(60)));
    assert_eq!(service.grid_cell(0, 3), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(0, 4), Some(GridCell::Hold));

    let (_directory, service) = converted(&["c4& c4"]);
    assert_eq!(service.grid_resolution(), Some(2));
    assert_eq!(service.grid_timed_rows(), 1);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(60)));

    let (_directory, mut service) = converted(&["c4& d4"]);
    assert_eq!(service.grid_resolution(), Some(4));
    assert_eq!(service.grid_command(0, 0), Some("Q100"));
    assert_eq!(service.grid_command(0, 1), Some("Q80"));

    // Editing regenerates equivalent gate behavior.
    service.set_grid_cell(0, 1, GridCell::Note(64)).unwrap();
    let text = service.voice(0).unwrap();
    assert!(text.contains("Q100") && text.contains("Q80"), "{text}");
    let mut reparse = service_with(&[text]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_command(0, 0), Some("Q100"));
    assert_eq!(reparse.grid_command(0, 1), Some("Q80"));
    assert_eq!(reparse.grid_cell(0, 1), Some(GridCell::Note(64)));

    let (_directory, service) = converted(&["Q50 c4& d4"]);
    assert_eq!(service.grid_command(0, 0), Some("Q50 Q100"));
    assert_eq!(service.grid_command(0, 1), Some("Q50"));
}

#[test]
fn pitch_boundaries_resolve_and_serialize_canonically() {
    let (_directory, service) = converted(&["O-1 C O9 B"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(0)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(131)));

    let (_directory, mut service) = converted(&["O9 B# c4"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(132)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(120)));
    service.set_grid_cell(0, 1, GridCell::Rest).unwrap();
    let text = service.voice(0).unwrap();
    assert!(text.contains("O9 B#"), "{text}");
    let mut reparse = service_with(&[text]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_cell(0, 0), Some(GridCell::Note(132)));

    let (_directory, service) = converted(&["O-1 C-"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(0)));
    let (_directory, service) = converted(&["C+4 C#4 C-4"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(61)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(61)));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(59)));

    // O/< /> resolve to absolute cells; K stays a command; regeneration emits
    // explicit octave changes deterministically.
    let (_directory, mut service) = converted(&["O5 C4 D4 K2 E4"]);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Note(72)));
    assert_eq!(service.grid_cell(0, 1), Some(GridCell::Note(74)));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(76)));
    assert_eq!(service.grid_command(0, 2), Some("K2"));
    service.set_grid_cell(0, 1, GridCell::Rest).unwrap();
    let text = service.voice(0).unwrap();
    assert!(text.contains("O5"), "{text}");
    let mut reparse = service_with(&[text]).1;
    reparse.convert_to_grid().unwrap();
    assert_eq!(reparse.grid_cell(0, 2), Some(GridCell::Note(76)));
    assert_eq!(reparse.grid_command(0, 2), Some("K2"));
}

#[test]
fn state_commands_attach_to_boundary_rows_or_tail() {
    let (_directory, service) = converted(&["V50 @2 c4 Q40 d4"]);
    assert_eq!(service.grid_command(0, 0), Some("V50 @2"));
    assert_eq!(service.grid_command(0, 1), Some("Q40"));
    assert_eq!(service.grid_tail(0), Some(""));

    let (_directory, service) = converted(&["@env1{127,10,64} c4 V60 @2 @env2"]);
    assert_eq!(service.grid_command(0, 0), Some("@ENV1{127,10,64}"));
    assert_eq!(service.grid_tail(0), Some("V60 @2 @ENV2"));

    let (_directory, service) = converted(&["V50 @2"]);
    assert_eq!(service.grid_timed_rows(), 0);
    assert_eq!(service.grid_voice_timed(0), Some(false));
    assert_eq!(service.grid_tail(0), Some("V50 @2"));
    assert_eq!(service.grid_resolution(), Some(16));

    let (_directory, service) = converted(&["T140 V50"]);
    assert_eq!(service.shared_tempo(), 140);
    assert_eq!(service.grid_tail(0), Some("V50"));

    // First Note on an eventless voice moves its tail into row 0.
    let (_directory, mut service) = converted(&["V50"]);
    service.set_grid_cell(0, 2, GridCell::Note(60)).unwrap();
    assert_eq!(service.grid_timed_rows(), 3);
    assert_eq!(service.grid_cell(0, 0), Some(GridCell::Hold));
    assert_eq!(service.grid_cell(0, 2), Some(GridCell::Note(60)));
    assert_eq!(service.grid_command(0, 0), Some("V50"));
    assert_eq!(service.grid_tail(0), Some(""));
    assert_eq!(service.voice(0), Some("T120 V50 R8 C16"));
}

#[test]
fn shared_tempo_lifts_leading_t_and_refuses_multi_voice_divergence() {
    let (_directory, mut service) = converted(&["T140 c4 d4"]);
    assert_eq!(service.shared_tempo(), 140);
    service.set_grid_cell(0, 0, GridCell::Note(61)).unwrap();
    assert!(service.voice(0).unwrap().starts_with("T140 "));

    let (_directory, mut service) = converted(&["c4 T140 d4"]);
    assert_eq!(service.shared_tempo(), 120);
    assert_eq!(service.grid_command(0, 1), Some("T140"));
    service.set_grid_cell(0, 1, GridCell::Note(64)).unwrap();
    let text = service.voice(0).unwrap();
    assert!(text.contains("T140"), "{text}");
    assert!(text.starts_with("T120 "), "{text}");

    let (_directory, mut service) = service_with(&["T140 c4", "c4"]);
    let reasons = conversion_reasons(service.convert_to_grid().unwrap_err());
    assert!(
        reasons
            .iter()
            .any(|(voice, message)| *voice == 2 && message.contains("tempo"))
    );
    assert!(!service.grid_synced());

    let (_directory, mut service) = service_with(&["c4 T140 d4", "e4"]);
    let reasons = conversion_reasons(service.convert_to_grid().unwrap_err());
    assert!(
        reasons
            .iter()
            .any(|(voice, message)| *voice == 1 && message.contains("post-event"))
    );

    let (_directory, mut service) = service_with(&["T140", "T140 c4"]);
    service.convert_to_grid().unwrap();
    assert_eq!(service.shared_tempo(), 140);
    assert_eq!(service.grid_voice_timed(0), Some(false));
    assert_eq!(service.grid_tail(0), Some(""));

    let (_directory, mut service) = service_with(&["T140", "c4"]);
    let reasons = conversion_reasons(service.convert_to_grid().unwrap_err());
    assert!(
        reasons
            .iter()
            .any(|(voice, message)| *voice == 2 && message.contains("tempo"))
    );
}
