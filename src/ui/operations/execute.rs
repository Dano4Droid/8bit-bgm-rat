//! Operation execution: the one entry point UI handlers and the API call.
//!
//! Reads never touch app state. Document mutations keep the existing
//! per-operation undo/dirty semantics of the handlers they replace (one
//! snapshot, then `mark_edited`, except the documented carve-outs) and
//! return summary facts; UI-only follow-ups (selection fixes, status text,
//! dialogs) stay in the calling handler.

use crate::model::ids::PatternId;
use crate::model::note::bpm;
use crate::storage::{list_songs, load_song, song_path};

use super::super::app::App;
use super::super::files::{FileKind, FileRow};
use super::outputs::OperationOutput;
use super::requests::OperationRequest;
use super::support::{open_song, pattern};
use super::types::{ConfirmationKind, OperationError, require_confirmation};
use super::validate::validate_pattern_name;
use super::{
    app_state_ops, arrangement_ops, batch, chord_ops, context_ops, doc_ops, duration_ops,
    export_ops, file_ops, generator_ops, library_cell_ops, library_create, library_edit_ops,
    library_ops, preset_ops, save_as_ops, song_analysis, step_ops, template_ops, timing_ops,
    undo_ops,
};

/// Execute one operation against the live app. Callers go through the
/// origin-tracked wrappers in [`super::summary_recording`]; this is the
/// shared dispatch both of them run.
pub(crate) fn execute_inner(
    app: &mut App,
    request: OperationRequest,
) -> Result<OperationOutput, OperationError> {
    match request {
        OperationRequest::ListSongs => song_list(app).map(OperationOutput::SongList),
        OperationRequest::RenamePattern { pattern_id, name } => {
            rename_pattern(app, pattern_id, &name)
        }
        OperationRequest::DeletePattern { pattern_id, flags } => {
            delete_pattern(app, pattern_id, &flags)
        }
        OperationRequest::SetSongMetadata {
            title,
            author,
            notes,
        } => doc_ops::set_song_metadata(app, title, author, notes),
        OperationRequest::NewPattern { name } => doc_ops::new_pattern(app, name),
        OperationRequest::CopyPattern { pattern_id } => doc_ops::copy_pattern(app, pattern_id),
        OperationRequest::MovePattern {
            pattern_id,
            to_index,
        } => doc_ops::move_pattern(app, pattern_id, to_index),
        OperationRequest::ToggleRegenRow { pattern_id, lane } => {
            doc_ops::toggle_regen_row(app, pattern_id, lane)
        }
        OperationRequest::SetPatternLayout { pattern_id, layout } => {
            context_ops::set_pattern_layout(app, pattern_id, layout)
        }
        OperationRequest::SetChordSpan {
            pattern_id,
            loc,
            notes,
            base,
        } => context_ops::set_chord_span(app, pattern_id, loc, notes, base),
        OperationRequest::DeleteChordSpan { pattern_id, loc } => {
            context_ops::delete_chord_span(app, pattern_id, loc)
        }
        OperationRequest::InsertArrangementReference { pattern_id, slot } => {
            arrangement_ops::insert_arrangement_reference(app, pattern_id, slot)
        }
        OperationRequest::ReplaceArrangementReference { pattern_id, slot } => {
            arrangement_ops::replace_arrangement_reference(app, pattern_id, slot)
        }
        OperationRequest::DuplicateArrangementSlot { slot } => {
            arrangement_ops::duplicate_arrangement_slot(app, slot)
        }
        OperationRequest::DuplicateArrangementSlotAsPattern { slot } => {
            arrangement_ops::duplicate_arrangement_slot_as_pattern(app, slot)
        }
        OperationRequest::RemoveArrangementSlot { slot } => {
            arrangement_ops::remove_arrangement_slot(app, slot)
        }
        OperationRequest::MoveArrangementSlot { slot, to } => {
            arrangement_ops::move_arrangement_slot(app, slot, to)
        }
        OperationRequest::SetPlayRange {
            play_start,
            play_end,
        } => arrangement_ops::set_play_range(app, play_start, play_end),
        OperationRequest::ResetPlayRange => arrangement_ops::reset_play_range(app),
        OperationRequest::CycleSongBpm { delta } => arrangement_ops::cycle_song_bpm(app, delta),
        OperationRequest::SetStepLaneNote {
            pattern_id,
            step,
            lane,
            note,
        } => step_ops::set_step_lane_note(app, pattern_id, step, lane, note),
        OperationRequest::ClearStepLane {
            pattern_id,
            step,
            lane,
        } => step_ops::clear_step_lane(app, pattern_id, step, lane),
        OperationRequest::ClearStepTiming { pattern_id, step } => {
            step_ops::clear_step_timing(app, pattern_id, step)
        }
        OperationRequest::DeleteStepRange {
            pattern_id,
            start_step,
            end_step,
            lanes,
            include_timing,
        } => step_ops::delete_step_range(
            app,
            pattern_id,
            start_step,
            end_step,
            &lanes,
            include_timing,
        ),
        OperationRequest::TransposeStepRange {
            pattern_id,
            start_step,
            end_step,
            lanes,
            delta,
        } => step_ops::transpose_step_range(app, pattern_id, start_step, end_step, &lanes, delta),
        OperationRequest::SetStepTiming {
            pattern_id,
            step,
            speed,
            meter,
            step_denominator,
        } => timing_ops::set_step_timing(app, pattern_id, step, speed, meter, step_denominator),
        OperationRequest::SetLaneControls {
            pattern_id,
            step,
            lane,
            tone,
            volume,
            gate,
        } => timing_ops::set_lane_controls(app, pattern_id, step, lane, tone, volume, gate),
        OperationRequest::GetLibrary => library_ops::get_library(app),
        OperationRequest::GetSongGenerator => library_ops::get_song_generator(app),
        OperationRequest::GetSongDuration => duration_ops::get_song_duration(app),
        OperationRequest::AnalyzeSong => song_analysis::analyze_song(app),
        OperationRequest::AddLibraryItem { kind } => library_create::add_library_item(app, kind),
        OperationRequest::CopyLibraryItem { kind, id } => {
            library_create::copy_library_item(app, kind, id)
        }
        OperationRequest::DeleteLibraryItem { kind, id } => {
            library_ops::delete_library_item(app, kind, id)
        }
        OperationRequest::MoveLibraryItem { kind, id, to_index } => {
            library_ops::move_library_item(app, kind, id, to_index)
        }
        OperationRequest::RenameLibraryItem { kind, id, name } => {
            library_ops::rename_library_item(app, kind, id, &name)
        }
        OperationRequest::ResetLibrary => library_ops::reset_library(app),
        OperationRequest::UpdatePreset { id, fields } => preset_ops::update_preset(app, id, fields),
        OperationRequest::UpdateTone { id, fields } => {
            library_edit_ops::update_tone(app, id, fields)
        }
        OperationRequest::UpdateInstrument { id, fields } => {
            library_edit_ops::update_instrument(app, id, fields)
        }
        OperationRequest::UpdateGenerator { fields } => {
            library_edit_ops::update_generator(app, fields)
        }
        OperationRequest::SetBassCell {
            id,
            final_row,
            column,
            value,
        } => library_cell_ops::set_bass_cell(app, id, final_row, column, value),
        OperationRequest::CopyBassBasicToFinal { id } => {
            library_cell_ops::copy_bass_basic_to_final(app, id)
        }
        OperationRequest::SetDrumCell {
            id,
            final_row,
            column,
            value,
        } => library_cell_ops::set_drum_cell(app, id, final_row, column, value),
        OperationRequest::SetDrumRows {
            id,
            basic,
            final_row,
        } => library_cell_ops::set_drum_rows(app, id, basic, final_row),
        OperationRequest::SetRhythmCell { id, column, cell } => {
            library_cell_ops::set_rhythm_cell(app, id, column, cell)
        }
        OperationRequest::SetChordBars { id, bars } => chord_ops::set_chord_bars(app, id, bars),
        OperationRequest::CreateChordProgression {
            name,
            bars,
            entries,
        } => chord_ops::create_chord_progression(app, name, bars, entries),
        OperationRequest::AddChordEntry { id, at_index } => {
            chord_ops::add_chord_entry(app, id, at_index)
        }
        OperationRequest::DeleteChordEntry { id, index } => {
            chord_ops::delete_chord_entry(app, id, index)
        }
        OperationRequest::SetChordEntryLoc { id, index, loc } => {
            chord_ops::set_chord_entry_loc(app, id, index, loc)
        }
        OperationRequest::ToggleChordEntryKind { id, index } => {
            chord_ops::toggle_chord_entry_kind(app, id, index)
        }
        OperationRequest::SetChordEntryRepeat { id, index, target } => {
            chord_ops::set_chord_entry_repeat(app, id, index, target)
        }
        OperationRequest::SetChordEntryRole {
            id,
            index,
            cell,
            role,
        } => chord_ops::set_chord_entry_role(app, id, index, cell, role),
        OperationRequest::SetChordEntryMask { id, index, notes } => {
            chord_ops::set_chord_entry_mask(app, id, index, notes)
        }
        OperationRequest::GenerateSong { generator, flags } => {
            generator_ops::generate_song_op(app, generator, &flags)
        }
        OperationRequest::GeneratePattern {
            seed,
            pattern_chord,
            pattern_entry,
            params,
            timing,
            pool_index,
            arrangement_slot,
        } => generator_ops::generate_pattern_op(
            app,
            seed,
            pattern_chord,
            pattern_entry,
            params,
            timing,
            pool_index,
            arrangement_slot,
        ),
        OperationRequest::RegeneratePattern {
            pattern_id,
            keep_seed,
            seed,
            dry_run,
            overrides,
            freeze,
        } => generator_ops::regenerate_pattern_op(
            app, pattern_id, keep_seed, seed, dry_run, overrides, &freeze,
        ),
        OperationRequest::RegenerateArrangementSlot {
            slot,
            keep_seed,
            seed,
            dry_run,
            overrides,
            freeze,
        } => generator_ops::regenerate_arrangement_slot_op(
            app, slot, keep_seed, seed, dry_run, overrides, &freeze,
        ),
        OperationRequest::RebuildPattern { pattern_id } => {
            generator_ops::rebuild_pattern_op(app, pattern_id)
        }
        OperationRequest::CommitTranspose {
            transpose,
            keep_notes,
            pattern_id,
        } => generator_ops::commit_transpose(app, transpose, keep_notes, pattern_id),
        OperationRequest::NewSong { flags } => file_ops::new_song(app, &flags),
        OperationRequest::OpenSong { name, flags } => file_ops::open_song(app, &name, &flags),
        OperationRequest::SaveSong => file_ops::save_bound_song(app),
        OperationRequest::SaveSongAs { name, flags } => {
            save_as_ops::save_song_as(app, &name, &flags)
        }
        OperationRequest::RenameSong {
            name,
            new_name,
            flags,
        } => file_ops::rename_song(app, &name, &new_name, &flags),
        OperationRequest::DeleteSong { name, flags } => file_ops::delete_song(app, &name, &flags),
        OperationRequest::StartSongPlayback => app_state_ops::start_song_playback(app),
        OperationRequest::StartTrackerPlayback => app_state_ops::start_tracker_playback(app),
        OperationRequest::StopPlayback => app_state_ops::stop_playback(app),
        OperationRequest::GetPlayback => app_state_ops::get_playback(app),
        OperationRequest::SetSongLooping { looping } => {
            app_state_ops::set_song_looping(app, looping)
        }
        OperationRequest::GetSettings => app_state_ops::get_settings(app),
        OperationRequest::GetSong => app_state_ops::get_song(app),
        OperationRequest::SetInputOctave { input_octave } => {
            app_state_ops::set_input_octave(app, input_octave)
        }
        OperationRequest::ListTemplates => template_ops::list_templates(app),
        OperationRequest::CreateTemplate { name, flags } => {
            template_ops::create_template(app, &name, &flags)
        }
        OperationRequest::RenameTemplate {
            name,
            new_name,
            flags,
        } => template_ops::rename_template(app, &name, &new_name, &flags),
        OperationRequest::DeleteTemplate { name, flags } => {
            template_ops::delete_template(app, &name, &flags)
        }
        OperationRequest::SaveTemplateFromSong { name, flags } => {
            template_ops::save_template_from_song(app, &name, &flags)
        }
        OperationRequest::ApplyTemplate { name } => template_ops::apply_template(app, &name),
        OperationRequest::ExportSong => export_ops::export_song(app),
        OperationRequest::Undo => undo_ops::undo(app),
        OperationRequest::Redo => undo_ops::redo(app),
        OperationRequest::ApplyOps { ops } => batch::apply_ops(app, ops),
    }
}

/// Every song file in the workspace with its table metadata. An unreadable
/// song still lists, with empty metadata, exactly as the Files table showed.
fn song_list(app: &App) -> Result<Vec<FileRow>, OperationError> {
    let entries = list_songs(&app.dir).map_err(|error| OperationError::Io {
        message: error.to_string(),
    })?;
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let path = song_path(&app.dir, &entry.name);
        let (title, bpm, bars, patterns) = match load_song(&path) {
            Ok(song) => (
                song.metadata.title.clone(),
                Some(bpm(song.generator.speed)),
                song.arrangement.len(),
                song.patterns.len(),
            ),
            Err(_) => (String::new(), None, 0, 0),
        };
        rows.push(FileRow {
            kind: FileKind::Song,
            name: entry.name,
            title,
            bpm,
            bars,
            patterns,
            modified: entry.modified,
        });
    }
    Ok(rows)
}

fn rename_pattern(
    app: &mut App,
    pattern_id: PatternId,
    name: &str,
) -> Result<OperationOutput, OperationError> {
    let current = pattern(open_song(app)?, pattern_id)?.name.clone();
    // An unchanged name is a no-op before validation, snapshot and dirty
    // marking — the semantics the rename prompt has always had, so a stored
    // overlong name can still be confirmed as-is.
    if current == name {
        return Ok(OperationOutput::PatternRenamed {
            pattern_id,
            previous_name: current,
            name: name.to_owned(),
            changed: false,
        });
    }
    validate_pattern_name(name)?;
    app.push_undo();
    if let Some(pattern) = app
        .song
        .as_mut()
        .and_then(|song| song.patterns.iter_mut().find(|p| p.id == pattern_id))
    {
        pattern.name = name.to_owned();
    }
    app.mark_edited();
    Ok(OperationOutput::PatternRenamed {
        pattern_id,
        previous_name: current,
        name: name.to_owned(),
        changed: true,
    })
}

fn delete_pattern(
    app: &mut App,
    pattern_id: PatternId,
    flags: &super::types::ConfirmFlags,
) -> Result<OperationOutput, OperationError> {
    let (name, uses) = {
        let song = open_song(app)?;
        let pattern = pattern(song, pattern_id)?;
        let uses = song
            .arrangement
            .iter()
            .filter(|slot| **slot == pattern_id)
            .count();
        (pattern.name.clone(), uses)
    };
    if uses > 0 {
        require_confirmation(
            ConfirmationKind::Confirm,
            flags,
            format!("pattern \"{name}\" is used by {uses} arrangement slot(s)"),
        )?;
    }
    app.push_undo();
    let removed_slots = {
        let Some(song) = app.song.as_mut() else {
            return Err(OperationError::NotFound {
                resource: "open song".to_owned(),
            });
        };
        song.patterns.retain(|pattern| pattern.id != pattern_id);
        let before = song.arrangement.len();
        song.arrangement.retain(|slot| *slot != pattern_id);
        before - song.arrangement.len()
    };
    app.clamp_play_range();
    app.mark_edited();
    Ok(OperationOutput::PatternDeleted {
        pattern_id,
        name,
        removed_slots,
    })
}
