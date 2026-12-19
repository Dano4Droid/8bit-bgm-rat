//! Arrangement-slot target baseline resolution at the app render seam:
//! current source pattern, stale/missing blanks, and clone advancement.

use ratatui::crossterm::event::KeyCode;

use super::regeneration_baseline::{OVERRIDE_LABELS, field_columns, frame_string_lines};
use super::regeneration_slot_support::{
    frame as slot_frame, open_slot_overlay, shared_slot_setup, unique_slot_setup,
};
use super::{app, press, select_regen_row};
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::ui::operations::{OperationRequest, execute};
use crate::ui::regeneration::Row;

#[test]
fn arrangement_slot_baseline_uses_slot_source_and_blanks_when_stale_or_missing() {
    let (_directory, mut app, _log) = app();
    let source = unique_slot_setup(&mut app);
    let library = app.song.as_ref().unwrap().libraries.clone();
    let bass = library.bass[0].clone();
    {
        let pattern = app
            .song
            .as_mut()
            .unwrap()
            .patterns
            .iter_mut()
            .find(|pattern| pattern.id == source)
            .unwrap();
        let origin = pattern.origin.as_mut().unwrap();
        origin.params.bass = bass.id;
        origin.bass_row = RowChoice::Final;
        pattern.layout = Some(Layout::REVERB);
    }
    open_slot_overlay(&mut app, 0);
    let lines = super::regeneration_baseline::frame(&mut app, 70);
    assert_eq!(
        field_columns(&lines, "bass").1,
        format!("{} {}", bass.id, bass.name)
    );
    assert_eq!(field_columns(&lines, "bass row").1, "final");
    assert_eq!(field_columns(&lines, "default layout").1, "reverb");

    // Removing the slot turns the target stale: baselines blank out without
    // panicking and the existing stale-target preview refusal still fires.
    execute(
        &mut app,
        OperationRequest::RemoveArrangementSlot { slot: 0 },
    )
    .expect("slot removed");
    let lines = super::regeneration_baseline::frame(&mut app, 70);
    for label in OVERRIDE_LABELS {
        let (value, baseline) = field_columns(&lines, label);
        assert_eq!(value, "unchanged", "{label} editable column unchanged");
        assert_eq!(baseline, "", "{label} baseline blank on stale target");
    }
    select_regen_row(&mut app, Row::PreviewCandidate);
    press(&mut app, KeyCode::Enter);
    let error = app
        .regeneration
        .as_ref()
        .unwrap()
        .error
        .clone()
        .expect("stale preview refused");
    assert!(error.contains("slot 0"), "{error}");

    // A missing source pattern also blanks baselines.
    let (_directory, mut app, _log) = super::app();
    let source = unique_slot_setup(&mut app);
    open_slot_overlay(&mut app, 0);
    app.song
        .as_mut()
        .unwrap()
        .patterns
        .retain(|pattern| pattern.id != source);
    let lines = super::regeneration_baseline::frame(&mut app, 70);
    for label in OVERRIDE_LABELS {
        assert_eq!(
            field_columns(&lines, label).1,
            "",
            "{label} baseline blank on missing pattern"
        );
    }

    // After a shared-slot commit repoints the slot to its clone, the baseline
    // advances to the clone's stored origin.
    let (_directory, mut app, _log) = super::app();
    let (_source, _sibling) = shared_slot_setup(&mut app);
    open_slot_overlay(&mut app, 2);
    let before = slot_frame(&mut app);
    let original_bass = field_columns(&frame_string_lines(&before), "bass").1;
    select_regen_row(&mut app, Row::Bass);
    let mut override_value = String::new();
    for _ in 0..library.bass.len() + 1 {
        press(&mut app, KeyCode::Right);
        let current = slot_frame(&mut app);
        let (value, _) = field_columns(&frame_string_lines(&current), "bass");
        if value != original_bass {
            override_value = value;
            break;
        }
    }
    assert!(!override_value.is_empty(), "bass override differs");
    select_regen_row(&mut app, Row::CommitRegeneration);
    press(&mut app, KeyCode::Enter);
    let after = slot_frame(&mut app);
    assert!(
        after.contains("Committed —"),
        "shared-slot commit succeeds:\n{after}"
    );
    assert_eq!(
        field_columns(&frame_string_lines(&after), "bass").1,
        override_value,
        "baseline advances to the clone"
    );
    assert_ne!(override_value, original_bass);
}
