//! Song/pattern document edits (ticket 05): metadata, pool-pattern
//! create/copy/move, regen rows, pattern layout and chord spans — undo/dirty
//! semantics, summaries and structured errors at the operation seam.

use super::{app_with_pattern, pattern_name};
use crate::model::layout::Layout;
use crate::model::song::RowChoice;
use crate::ui::operations::{OperationOutput, OperationRequest, RegenLane, execute};

fn pattern_names(app: &crate::ui::App) -> Vec<String> {
    app.song
        .as_ref()
        .expect("song")
        .patterns
        .iter()
        .map(|pattern| pattern.name.clone())
        .collect()
}

#[test]
fn setting_song_metadata_takes_one_snapshot_marks_dirty_and_summarises() {
    let (_directory, mut app, _id) = app_with_pattern();

    let output = execute(
        &mut app,
        OperationRequest::SetSongMetadata {
            title: Some("Anthem".to_owned()),
            author: Some("Rat".to_owned()),
            notes: None,
        },
    )
    .expect("metadata update succeeds");

    let metadata = &app.song.as_ref().expect("song").metadata;
    assert_eq!(metadata.title, "Anthem");
    assert_eq!(metadata.author, "Rat");
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let OperationOutput::SongMetadataUpdated {
        title,
        author,
        changed,
        ..
    } = &output
    else {
        panic!("expected a metadata result, got {output:?}");
    };
    assert_eq!(title, "Anthem");
    assert_eq!(author, "Rat");
    assert!(changed);
    assert_eq!(output.summary().as_deref(), Some("Updated song metadata"));
}

#[test]
fn setting_song_metadata_to_the_current_values_is_a_noop() {
    let (_directory, mut app, _id) = app_with_pattern();
    let current = app.song.as_ref().expect("song").metadata.clone();

    let output = execute(
        &mut app,
        OperationRequest::SetSongMetadata {
            title: Some(current.title.clone()),
            author: None,
            notes: Some(current.notes.clone()),
        },
    )
    .expect("unchanged metadata succeeds");

    let OperationOutput::SongMetadataUpdated { changed, .. } = output else {
        panic!("expected a metadata result");
    };
    assert!(!changed);
    assert!(app.undo.is_empty());
    assert!(!app.dirty);
    assert_eq!(output.summary(), None);
}

#[test]
fn creating_a_pattern_defaults_its_name_and_takes_one_snapshot() {
    let (_directory, mut app, _id) = app_with_pattern();

    let output =
        execute(&mut app, OperationRequest::NewPattern { name: None }).expect("create succeeds");

    let OperationOutput::PatternCreated { pattern_id, name } = &output else {
        panic!("expected a created result, got {output:?}");
    };
    assert_eq!(name, "Pattern 2");
    assert_eq!(pattern_name(&app, *pattern_id), "Pattern 2");
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        output.summary().as_deref(),
        Some("Created pattern \"Pattern 2\"")
    );

    let output = execute(
        &mut app,
        OperationRequest::NewPattern {
            name: Some("Lead".to_owned()),
        },
    )
    .expect("named create succeeds");
    assert_eq!(
        output.summary().as_deref(),
        Some("Created pattern \"Lead\"")
    );

    let error = execute(
        &mut app,
        OperationRequest::NewPattern {
            name: Some(String::new()),
        },
    )
    .expect_err("empty name refuses");
    assert_eq!(error.code(), "validation_failed");
    assert_eq!(app.song.as_ref().expect("song").patterns.len(), 3);
    assert_eq!(app.undo.len(), 2, "the refused create took no snapshot");
}

#[test]
fn copying_a_pattern_clones_it_under_a_new_id_with_a_star_name() {
    let (_directory, mut app, id) = app_with_pattern();
    let source_name = pattern_name(&app, id);

    let output =
        execute(&mut app, OperationRequest::CopyPattern { pattern_id: id }).expect("copy succeeds");

    let OperationOutput::PatternCopied {
        pattern_id,
        source_pattern_id,
        name,
        ..
    } = &output
    else {
        panic!("expected a copied result, got {output:?}");
    };
    assert_ne!(pattern_id, &id);
    assert_eq!(source_pattern_id, &id);
    assert_eq!(name, &format!("{source_name}*"));
    assert_eq!(pattern_name(&app, *pattern_id), *name);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        output.summary(),
        Some(format!("Copied pattern \"{source_name}\" to \"{name}\""))
    );

    let error = execute(&mut app, OperationRequest::CopyPattern { pattern_id: 999 })
        .expect_err("missing source refuses");
    assert_eq!(error.code(), "not_found");
    assert_eq!(app.undo.len(), 1);
}

#[test]
fn moving_a_pattern_reorders_the_pool_and_validates_its_targets() {
    let (_directory, mut app, first) = app_with_pattern();
    let second = match execute(&mut app, OperationRequest::NewPattern { name: None })
        .expect("second pattern")
    {
        OperationOutput::PatternCreated { pattern_id, .. } => pattern_id,
        other => panic!("expected created, got {other:?}"),
    };
    let third = match execute(&mut app, OperationRequest::NewPattern { name: None })
        .expect("third pattern")
    {
        OperationOutput::PatternCreated { pattern_id, .. } => pattern_id,
        other => panic!("expected created, got {other:?}"),
    };
    app.undo.clear();
    app.redo.clear();
    app.dirty = false;
    let names_before = pattern_names(&app);

    // Moving to the current index is a no-op.
    let output = execute(
        &mut app,
        OperationRequest::MovePattern {
            pattern_id: second,
            to_index: 1,
        },
    )
    .expect("same-index move succeeds");
    assert_eq!(output.summary(), None);
    assert!(app.undo.is_empty() && !app.dirty);

    let output = execute(
        &mut app,
        OperationRequest::MovePattern {
            pattern_id: first,
            to_index: 2,
        },
    )
    .expect("move succeeds");
    let OperationOutput::PatternMoved {
        from, to, changed, ..
    } = &output
    else {
        panic!("expected a moved result, got {output:?}");
    };
    assert_eq!((*from, *to, *changed), (0, 2, true));
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        pattern_names(&app),
        vec![
            names_before[1].clone(),
            names_before[2].clone(),
            names_before[0].clone()
        ]
    );
    assert_eq!(
        output.summary(),
        Some(format!("Moved pattern \"{}\" from 0 to 2", names_before[0]))
    );

    let error = execute(
        &mut app,
        OperationRequest::MovePattern {
            pattern_id: third,
            to_index: 3,
        },
    )
    .expect_err("index past the pool end refuses");
    assert_eq!(error.code(), "validation_failed");
    let error = execute(
        &mut app,
        OperationRequest::MovePattern {
            pattern_id: 999,
            to_index: 0,
        },
    )
    .expect_err("missing pattern refuses");
    assert_eq!(error.code(), "not_found");
    assert_eq!(app.undo.len(), 1, "refused moves take no snapshot");
}

#[test]
fn toggling_a_regen_row_flips_the_stored_row_once() {
    let (_directory, mut app, id) = app_with_pattern();

    // A hand-made pattern has no origin: a true no-op.
    let output = execute(
        &mut app,
        OperationRequest::ToggleRegenRow {
            pattern_id: id,
            lane: RegenLane::Bass,
        },
    )
    .expect("hand-made toggle succeeds");
    let OperationOutput::PatternRegenRowToggled { changed, .. } = output else {
        panic!("expected a regen-row result");
    };
    assert!(!changed);
    assert!(app.undo.is_empty() && !app.dirty);
    assert_eq!(output.summary(), None);

    let params = crate::model::song::GeneratorParams::from(
        &app.song.as_ref().expect("song").generator.clone(),
    );
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .origin = Some(crate::model::song::PatternOrigin {
        seed: 1,
        params,
        bass_row: RowChoice::Basic,
        drums_row: RowChoice::Final,
        entries: Vec::new(),
    });

    let output = execute(
        &mut app,
        OperationRequest::ToggleRegenRow {
            pattern_id: id,
            lane: RegenLane::Bass,
        },
    )
    .expect("bass toggle succeeds");
    let OperationOutput::PatternRegenRowToggled {
        lane, row, changed, ..
    } = &output
    else {
        panic!("expected a regen-row result, got {output:?}");
    };
    assert_eq!(*lane, RegenLane::Bass);
    assert_eq!(*row, Some(RowChoice::Final));
    assert!(changed);
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    let name = pattern_name(&app, id);
    assert_eq!(
        output.summary(),
        Some(format!("Set bass regen row of pattern \"{name}\" to final"))
    );

    let error = execute(
        &mut app,
        OperationRequest::ToggleRegenRow {
            pattern_id: 999,
            lane: RegenLane::Drums,
        },
    )
    .expect_err("missing pattern refuses");
    assert_eq!(error.code(), "not_found");
}

#[test]
fn setting_a_pattern_layout_sets_and_clears_the_override() {
    let (_directory, mut app, id) = app_with_pattern();

    let output = execute(
        &mut app,
        OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(Layout::DRUMS),
        },
    )
    .expect("layout set succeeds");
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .layout,
        Some(Layout::DRUMS)
    );
    assert!(output.summary().is_some());

    // Re-setting the same override is a no-op in the fresh (API) mode.
    let output = execute(
        &mut app,
        OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(Layout::DRUMS),
        },
    )
    .expect("same layout succeeds");
    assert_eq!(output.summary(), None);
    assert_eq!(app.undo.len(), 1, "no second snapshot for a no-op");

    execute(
        &mut app,
        OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: None,
        },
    )
    .expect("layout clear succeeds");
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .layout,
        None
    );

    let illegal = Layout {
        sub: true,
        drums: false,
        reverb: true,
    };
    let error = execute(
        &mut app,
        OperationRequest::SetPatternLayout {
            pattern_id: id,
            layout: Some(illegal),
        },
    )
    .expect_err("sub+reverb is not a legal layout");
    assert_eq!(error.code(), "validation_failed");
}
