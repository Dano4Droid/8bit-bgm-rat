//! Commit-side regeneration behavior: chord span resolution, lifecycle side
//! effects and undo/redo restoration, and tracker edits frozen into concrete
//! pattern cells.

use super::generator_tests::generated_app;
use crate::generator::FreezeToken;
use crate::model::chord::{ChordMask, ChordSpan};
use crate::model::ids::PatternId;
use crate::model::layout::Layout;
use crate::model::note::LaneNote;
use crate::model::step::{Lane, Step};
use crate::ui::App;
use crate::ui::operations::{OperationRequest, RegenOverrides, execute};
use crate::ui::playback::PlaybackKind;
use crate::ui::strip::{StepNote, StepView};

fn regen(
    pattern_id: PatternId,
    keep_seed: bool,
    seed: Option<u64>,
    dry_run: bool,
    overrides: Option<RegenOverrides>,
    freeze: Vec<FreezeToken>,
) -> OperationRequest {
    OperationRequest::RegeneratePattern {
        pattern_id,
        keep_seed,
        seed,
        dry_run,
        overrides,
        freeze,
    }
}

fn source(app: &App, id: PatternId) -> crate::model::song::Pattern {
    app.song
        .as_ref()
        .expect("song")
        .pattern(id)
        .expect("pattern")
        .clone()
}

#[test]
fn chord_spans_use_stored_spans_or_fall_back_to_generator_entry_zero() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let stored = vec![
        ChordSpan {
            loc: 0,
            notes: ChordMask::parse("901093090920").unwrap(),
            base: None,
        },
        ChordSpan {
            loc: 8,
            notes: ChordMask::parse("209019030909").unwrap(),
            base: Some(2),
        },
    ];
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .chord_spans = stored.clone();
    execute(&mut app, regen(id, false, None, false, None, Vec::new()))
        .expect("stored spans regenerate");
    assert_eq!(source(&app, id).chord_spans, stored);

    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .chord_spans
        .clear();
    execute(&mut app, regen(id, false, None, false, None, Vec::new()))
        .expect("empty spans fall back");
    assert_eq!(
        source(&app, id).chord_spans,
        vec![ChordSpan {
            loc: 0,
            notes: ChordMask::parse("209019030909").unwrap(),
            base: None,
        }]
    );
}

#[test]
fn commit_lifecycle_stops_playback_clears_markers_refreshes_tracker_and_undoes() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let sibling = ids[1];
    app.song.as_mut().expect("song").arrangement = vec![id, sibling, id];
    let before = source(&app, id);
    let sibling_before = source(&app, sibling);
    app.playing = PlaybackKind::Song;
    app.markers.update(Some(&StepView {
        slot: 0,
        step: 0,
        lanes: vec![(Lane::Bass, StepNote::Pitch(36))],
    }));
    app.song_focus = crate::ui::song::SongPane::Pool;
    app.pool_selection = Some(id);
    app.open_tracker_for_selection();
    app.tracker.as_mut().expect("tracker").lanes = vec![Lane::Melody];
    app.undo.clear();
    app.dirty = false;

    let overrides = RegenOverrides {
        layout: Some(Layout::REVERB),
        ..RegenOverrides::default()
    };
    execute(
        &mut app,
        regen(id, false, None, false, Some(overrides), Vec::new()),
    )
    .expect("commit lifecycle");
    assert_eq!(app.playing, PlaybackKind::Stopped);
    assert!(
        app.markers
            .encodings()
            .iter()
            .all(|(lane, _)| *lane != Lane::Bass)
    );
    assert_eq!(
        app.tracker.as_ref().expect("tracker").lanes,
        vec![Lane::Melody, Lane::Bass, Lane::Reverb, Lane::Sub],
        "tracker display lanes follow the new effective layout"
    );
    assert_eq!(app.undo.len(), 1);
    assert!(app.dirty);
    assert_eq!(
        app.song.as_ref().expect("song").arrangement,
        vec![id, sibling, id]
    );
    let stored = source(&app, id);
    assert_eq!(stored.layout, Some(Layout::REVERB));
    assert_eq!(source(&app, sibling), sibling_before);

    app.undo();
    assert_eq!(
        source(&app, id),
        before,
        "undo restores the previous pattern"
    );
    app.redo();
    assert_eq!(
        source(&app, id),
        stored,
        "redo reapplies the regenerated pattern"
    );
}

#[test]
fn regeneration_step_edits_stay_stored_when_their_lane_is_frozen() {
    let (_directory, mut app, ids) = generated_app();
    let id = ids[0];
    let mut edited: Vec<Step> = source(&app, id).steps;
    edited[3].bass = crate::model::step::LaneStep {
        note: LaneNote::Pitch(43),
        tone: Some(7),
        volume: Some(5),
        gate: Some(11),
    };
    app.song
        .as_mut()
        .expect("song")
        .patterns
        .iter_mut()
        .find(|pattern| pattern.id == id)
        .expect("pattern")
        .steps = edited;
    let frozen = source(&app, id).steps[3].bass;
    execute(
        &mut app,
        regen(
            id,
            false,
            None,
            false,
            None,
            vec![FreezeToken::Lane(Lane::Bass)],
        ),
    )
    .expect("frozen bass commit");
    assert_eq!(source(&app, id).steps[3].bass, frozen);
    assert_eq!(
        app.song
            .as_ref()
            .expect("song")
            .pattern(id)
            .expect("pattern")
            .steps[3]
            .bass
            .tone,
        Some(7)
    );
}
