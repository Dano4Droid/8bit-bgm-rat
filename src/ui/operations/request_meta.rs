//! The classification and stable-name tables for [`OperationRequest`],
//! kept apart from the request enum so neither file outgrows the ceiling.

use super::requests::OperationRequest;
use super::types::OperationClass;

impl OperationRequest {
    /// The side-effect family of this operation.
    pub fn classification(&self) -> OperationClass {
        match self {
            Self::ListSongs
            | Self::GetLibrary
            | Self::GetSongGenerator
            | Self::GetSongDuration
            | Self::AnalyzeSong
            | Self::GetPlayback
            | Self::GetSettings
            | Self::GetSong
            | Self::ListTemplates => OperationClass::Read,
            Self::StartSongPlayback
            | Self::StartTrackerPlayback
            | Self::StopPlayback
            | Self::SetInputOctave { .. } => OperationClass::AppState,
            Self::SetSongMetadata { .. }
            | Self::NewPattern { .. }
            | Self::CopyPattern { .. }
            | Self::MovePattern { .. }
            | Self::ToggleRegenRow { .. }
            | Self::SetPatternLayout { .. }
            | Self::SetChordSpan { .. }
            | Self::DeleteChordSpan { .. }
            | Self::InsertArrangementReference { .. }
            | Self::ReplaceArrangementReference { .. }
            | Self::DuplicateArrangementSlot { .. }
            | Self::DuplicateArrangementSlotAsPattern { .. }
            | Self::RemoveArrangementSlot { .. }
            | Self::MoveArrangementSlot { .. }
            | Self::SetPlayRange { .. }
            | Self::ResetPlayRange
            | Self::CycleSongBpm { .. }
            | Self::SetStepLaneNote { .. }
            | Self::ClearStepLane { .. }
            | Self::ClearStepTiming { .. }
            | Self::DeleteStepRange { .. }
            | Self::TransposeStepRange { .. }
            | Self::SetStepTiming { .. }
            | Self::SetLaneControls { .. }
            | Self::RenamePattern { .. }
            | Self::DeletePattern { .. }
            | Self::AddLibraryItem { .. }
            | Self::CopyLibraryItem { .. }
            | Self::DeleteLibraryItem { .. }
            | Self::MoveLibraryItem { .. }
            | Self::RenameLibraryItem { .. }
            | Self::ResetLibrary
            | Self::UpdatePreset { .. }
            | Self::UpdateTone { .. }
            | Self::UpdateInstrument { .. }
            | Self::UpdateGenerator { .. }
            | Self::SetBassCell { .. }
            | Self::CopyBassBasicToFinal { .. }
            | Self::SetDrumCell { .. }
            | Self::SetDrumRows { .. }
            | Self::SetRhythmCell { .. }
            | Self::SetChordBars { .. }
            | Self::CreateChordProgression { .. }
            | Self::AddChordEntry { .. }
            | Self::DeleteChordEntry { .. }
            | Self::SetChordEntryLoc { .. }
            | Self::ToggleChordEntryKind { .. }
            | Self::SetChordEntryRepeat { .. }
            | Self::SetChordEntryRole { .. }
            | Self::SetChordEntryMask { .. }
            | Self::GenerateSong { .. }
            | Self::GeneratePattern { .. }
            | Self::RegeneratePattern { .. }
            | Self::RegenerateArrangementSlot { .. }
            | Self::RebuildPattern { .. }
            | Self::CommitTranspose { .. }
            | Self::SetSongLooping { .. }
            | Self::Undo
            | Self::Redo
            | Self::ApplyOps { .. }
            | Self::ApplyTemplate { .. } => OperationClass::DocumentMutation,
            Self::NewSong { .. }
            | Self::OpenSong { .. }
            | Self::SaveSong
            | Self::SaveSongAs { .. }
            | Self::RenameSong { .. }
            | Self::DeleteSong { .. }
            | Self::CreateTemplate { .. }
            | Self::RenameTemplate { .. }
            | Self::DeleteTemplate { .. }
            | Self::SaveTemplateFromSong { .. }
            | Self::ExportSong => OperationClass::FileOperation,
        }
    }

    /// The stable operation name used by the API surface.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ListSongs => "list_songs",
            Self::RenamePattern { .. } => "rename_pattern",
            Self::DeletePattern { .. } => "delete_pattern",
            Self::SetSongMetadata { .. } => "set_song_metadata",
            Self::NewPattern { .. } => "new_pattern",
            Self::CopyPattern { .. } => "copy_pattern",
            Self::MovePattern { .. } => "move_pattern",
            Self::ToggleRegenRow { .. } => "toggle_regen_row",
            Self::SetPatternLayout { .. } => "set_pattern_layout",
            Self::SetChordSpan { .. } => "set_chord_span",
            Self::DeleteChordSpan { .. } => "delete_chord_span",
            Self::InsertArrangementReference { .. } => "insert_arrangement_reference",
            Self::ReplaceArrangementReference { .. } => "replace_arrangement_reference",
            Self::DuplicateArrangementSlot { .. } => "duplicate_arrangement_slot",
            Self::DuplicateArrangementSlotAsPattern { .. } => {
                "duplicate_arrangement_slot_as_pattern"
            }
            Self::RemoveArrangementSlot { .. } => "remove_arrangement_slot",
            Self::MoveArrangementSlot { .. } => "move_arrangement_slot",
            Self::SetPlayRange { .. } => "set_play_range",
            Self::ResetPlayRange => "reset_play_range",
            Self::CycleSongBpm { .. } => "cycle_song_bpm",
            Self::SetStepLaneNote { .. } => "set_step_lane_note",
            Self::ClearStepLane { .. } => "clear_step_lane",
            Self::ClearStepTiming { .. } => "clear_step_timing",
            Self::DeleteStepRange { .. } => "delete_step_range",
            Self::TransposeStepRange { .. } => "transpose_step_range",
            Self::SetStepTiming { .. } => "set_step_timing",
            Self::SetLaneControls { .. } => "set_lane_controls",
            Self::GetLibrary => "get_library",
            Self::GetSongGenerator => "get_song_generator",
            Self::GetSongDuration => "get_song_duration",
            Self::AnalyzeSong => "analyze_song",
            Self::AddLibraryItem { .. } => "add_library_item",
            Self::CopyLibraryItem { .. } => "copy_library_item",
            Self::DeleteLibraryItem { .. } => "delete_library_item",
            Self::MoveLibraryItem { .. } => "move_library_item",
            Self::RenameLibraryItem { .. } => "rename_library_item",
            Self::ResetLibrary => "reset_library",
            Self::UpdatePreset { .. } => "update_preset",
            Self::UpdateTone { .. } => "update_tone",
            Self::UpdateInstrument { .. } => "update_instrument",
            Self::UpdateGenerator { .. } => "update_generator",
            Self::SetBassCell { .. } => "set_bass_cell",
            Self::CopyBassBasicToFinal { .. } => "copy_bass_basic_to_final",
            Self::SetDrumCell { .. } => "set_drum_cell",
            Self::SetDrumRows { .. } => "set_drum_rows",
            Self::SetRhythmCell { .. } => "set_rhythm_cell",
            Self::SetChordBars { .. } => "set_chord_bars",
            Self::CreateChordProgression { .. } => "create_chord_progression",
            Self::AddChordEntry { .. } => "add_chord_entry",
            Self::DeleteChordEntry { .. } => "delete_chord_entry",
            Self::SetChordEntryLoc { .. } => "set_chord_entry_loc",
            Self::ToggleChordEntryKind { .. } => "toggle_chord_entry_kind",
            Self::SetChordEntryRepeat { .. } => "set_chord_entry_repeat",
            Self::SetChordEntryRole { .. } => "set_chord_entry_role",
            Self::SetChordEntryMask { .. } => "set_chord_entry_mask",
            Self::GenerateSong { .. } => "generate_song",
            Self::GeneratePattern { .. } => "generate_pattern",
            Self::RegeneratePattern { .. } => "regenerate_pattern",
            Self::RegenerateArrangementSlot { .. } => "regenerate_arrangement_slot",
            Self::RebuildPattern { .. } => "rebuild_pattern",
            Self::CommitTranspose { .. } => "commit_transpose",
            Self::NewSong { .. } => "new_song",
            Self::OpenSong { .. } => "open_song",
            Self::SaveSong => "save_song",
            Self::SaveSongAs { .. } => "save_song_as",
            Self::RenameSong { .. } => "rename_song",
            Self::DeleteSong { .. } => "delete_song",
            Self::StartSongPlayback => "start_song_playback",
            Self::StartTrackerPlayback => "start_tracker_playback",
            Self::StopPlayback => "stop_playback",
            Self::GetPlayback => "get_playback",
            Self::SetSongLooping { .. } => "set_song_looping",
            Self::GetSettings => "get_settings",
            Self::GetSong => "get_song",
            Self::SetInputOctave { .. } => "set_input_octave",
            Self::ListTemplates => "list_templates",
            Self::CreateTemplate { .. } => "create_template",
            Self::RenameTemplate { .. } => "rename_template",
            Self::DeleteTemplate { .. } => "delete_template",
            Self::SaveTemplateFromSong { .. } => "save_template_from_song",
            Self::ApplyTemplate { .. } => "apply_template",
            Self::ExportSong => "export_song",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::ApplyOps { .. } => "apply_ops",
        }
    }
}
