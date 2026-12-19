//! The SFX help topic: the self-contained SFX tab, its keys, editing
//! surfaces, playback modes, files, export and single-document mode lock.
//!
//! Entries are hand-authored from the README SFX contract and the current
//! SFX handlers; no binding or message is invented here.

use super::help_blocks::{Topic, TopicBlock};

/// The SFX topic: workflow, keys, text pane, grid, command overlay, playback,
/// picker, saved files and mode lock.
pub const SFX_TOPIC: Topic = Topic {
    title: "SFX",
    blocks: &[
        TopicBlock::entry(
            "workflow",
            "the SFX tab is a self-contained SFX editor: paste Pyxel MML into the text pane, Convert to grid (Ctrl+G), edit grid cells and command cells, Play (F5), Save (Ctrl+S) and Export (Ctrl+E); every entry, New SFX and Open (including opening a saved SFX row in Files) starts in Neutral focus, so Tab into the text pane before typing; the app holds either one song or one SFX, never both",
        ),
        TopicBlock::entry(
            "one document",
            "entering SFX from Files with New SFX or by opening a saved SFX row runs Save / Discard / Cancel on a dirty song while loading the SFX before dropping the song (Cancel or a failed load stays on Files); closing SFX runs the same guard on a dirty SFX and returns to a fresh unsaved song on the Song tab",
        ),
        TopicBlock::entry(
            "mode lock",
            "while SFX is active only SFX and Files stay enabled: every other tab, music shortcut, Configs, Chat and song API operation is blocked or greyed; clicking or switching to a greyed tab shows Close SFX to return to music without switching, and Files stays reachable without closing or guarding the SFX; song API operations answer HTTP 404 not_found with message not found: no song active (SFX mode)",
        ),
        TopicBlock::entry(
            "close / quit",
            "Ctrl+W closes the active SFX after the dirty guard and returns to fresh music state; Ctrl+Q quits after the SFX dirty guard without returning to music",
        ),
        TopicBlock::subheading("Keys"),
        TopicBlock::entry(
            "Ctrl+S",
            "save the active SFX (works on both SFX and Files tabs); an untitled SFX opens the Save SFX as prompt",
        ),
        TopicBlock::entry(
            "Ctrl+Shift+S",
            "Save As prompt prefilled with the bound name; an existing other name asks Overwrite existing SFX <name>? with Overwrite / Cancel",
        ),
        TopicBlock::entry(
            "Ctrl+N",
            "new untitled SFX (dirty-guarded); works on both SFX and Files tabs, activates the SFX tab, and resets focus, loop off and entry octave O4",
        ),
        TopicBlock::entry(
            "Ctrl+O",
            "open the Open SFX picker overlay; browsing never guards the active document, only loading a chosen file guards a dirty SFX",
        ),
        TopicBlock::entry(
            "Ctrl+Z/Y",
            "undo / redo from either focus; status says Undone / Redone or Cannot undo / Cannot redo; any edit, undo, redo, close or quit stops playback",
        ),
        TopicBlock::entry(
            "Ctrl+E",
            "export: validate every voice, refuse nothing to export when no voice has a Note, prompt Save SFX as when untitled, then write export/sfx/<name>/voice-<index>.mml (0-based, non-empty voices) and remove stale voice-<n>.mml files; success shows Exported <paths>",
        ),
        TopicBlock::entry(
            "Ctrl+G",
            "convert all voices to the grid (exact, no quantization); success shows Converted to grid; any refusal shows per-voice reasons and leaves the grid stale",
        ),
        TopicBlock::entry(
            "Ctrl+B",
            "edit the shared start tempo (also click the SFX header); prompt SFX tempo, integer at least 1; bad input says tempo must be an integer of at least 1 BPM; success shows BPM <n>",
        ),
        TopicBlock::entry(
            "Ctrl+T",
            "trim the selected voice's end to the grid cursor row plus one; only shortens; success shows Trimmed, a no-op shows Nothing to trim, and a stale grid shows Convert to grid first (Ctrl+G)",
        ),
        TopicBlock::entry(
            "F2",
            "rename the active saved SFX (prefilled Rename SFX prompt); untitled shows save first; in the picker F2 renames the selected file",
        ),
        TopicBlock::entry(
            "F5",
            "Play / Stop the active SFX; invalid MML shows Pyxel's exact error, and a document without a Note shows nothing to play",
        ),
        TopicBlock::entry(
            "F6",
            "toggle loop at runtime (off on New/Open/Close, never saved); stale/text playback restarts from the start with the new flag, grid-synced playback applies it at the next pass boundary",
        ),
        TopicBlock::entry(
            "F7 / F8",
            "add an empty voice (max 4: SFX supports at most 4 voices) / remove the selected voice (min 1: SFX must keep at least 1 voice); F7 selects the new voice, F8 selects the nearest remaining",
        ),
        TopicBlock::entry(
            "Ctrl+1..4",
            "select an existing voice from either focus; a missing voice is ignored",
        ),
        TopicBlock::entry(
            "Tab",
            "cycle focus Neutral -> Text -> Grid -> Neutral and close the open typing undo group; Shift+Tab reverses the ring; entering SFX, New SFX and opening a saved SFX start in Neutral, switching between SFX and Files preserves the focus state, and the text-pane cursor appears only in Text focus",
        ),
        TopicBlock::entry(
            "neutral focus",
            "no key reaches the text pane or grid: printable characters, Enter, Backspace, Delete, arrows, PageUp/PageDown and Home/End are ignored; ? opens help, [ / ] cycle SFX and Files, bracketed paste is ignored, and the non-text SFX commands (F2, F5, F6, F7/F8, Ctrl+G, Ctrl+B, Ctrl+T, Ctrl+1..4, Alt+Left/Right) and document shortcuts still work; the header shows focus neutral",
        ),
        TopicBlock::entry(
            "Alt+Left/Right",
            "lower / raise the SFX entry octave O-1..O9 (also the strip << / >> arrows); shown as oct <n> in the header, resets to O4 on enter/New/Open",
        ),
        TopicBlock::entry(
            "? help",
            "opens this help in Neutral and Grid focus, and in the text pane and command overlay ? types normally; while help is open ? or Esc closes it, Up/Down or the wheel pages it, and every other key is ignored",
        ),
        TopicBlock::entry(
            "[ / ]",
            "in the text pane and command overlay they type; in Neutral and Grid focus they cycle the enabled tabs between SFX and Files, skipping greyed music tabs",
        ),
        TopicBlock::subheading("Text pane"),
        TopicBlock::entry(
            "type",
            "in Text focus printable keys insert at the cursor, including ?, [ and ]; Enter inserts a newline; Tab moves to Grid",
        ),
        TopicBlock::entry(
            "editing",
            "Backspace/Delete erase, Left/Right/Home/End move, Up/Down move between lines; bracketed paste inserts multiline text with CR/CRLF normalized to LF as one undo step only on the SFX tab in Text focus or inside the command overlay, and is ignored on Files and in Neutral or Grid focus",
        ),
        TopicBlock::entry(
            "validation",
            "text is authoritative and validated by Pyxel; invalid drafts stay editable but Convert, Play, Save, Save As and Export refuse with voice <n>: MML:<pos>: <message>; lowercase spellings Pyxel accepts (t120, r4, @env1) are valid",
        ),
        TopicBlock::entry(
            "stale",
            "manual text edits mark the grid stale, reset the header resolution to -, disable grid editing and show Convert to grid first (Ctrl+G)",
        ),
        TopicBlock::subheading("Grid"),
        TopicBlock::entry(
            "navigation",
            "Up/Down move a row, PageUp/PageDown move ten, Home/End jump to row 0 / the pad row, Left/Right move between note and command cells (moving into a voice selects it); Tab moves from Grid to Neutral, ? opens help, [ / ] cycle SFX and Files, and paste is ignored",
        ),
        TopicBlock::entry(
            "note keys",
            "c f v g b n j m k , l . write that note in the SFX entry octave and audition it; r / R / - write a rest; Space or Backspace writes a hold; a note or rest at a later row extends that voice",
        ),
        TopicBlock::entry(
            "Enter note",
            "on a note cell Enter starts or stops playback (same as F5)",
        ),
        TopicBlock::entry(
            "Enter command",
            "on a command cell Enter opens the command overlay when synced; a stale grid shows Convert to grid first (Ctrl+G); typing on a command cell shows Press Enter to edit command",
        ),
        TopicBlock::entry(
            "cells",
            "Note starts a note, Rest starts silence, Hold continues the current state; leading holds are silence/rest, holds after a note or rest extend it to the next event or the voice end; rows beyond a voice's length are blank",
        ),
        TopicBlock::entry(
            "pad row",
            "the ^ row marks the document timed height and is the next row to extend into; each voice's virtual voice-end tail cell sits in its own command column at its length row (row 0 for an eventless voice, L_v for a timed voice); editing that cell edits post-final-event or eventless state commands, and writing a later row extends the voice and moves a non-empty tail to the old end row",
        ),
        TopicBlock::entry(
            "pitch/octave",
            "note cells store absolute written pitches O-1..O9; flats normalize to sharp spelling; pitch 132 displays as B#9; K transposition stays a command; regeneration emits O<oct> only when the active octave differs",
        ),
        TopicBlock::entry(
            "note audition",
            "note entry and strip clicks audition through Pyxel's tone bank with the selected voice's effective @ (cursor row synced, first Note stale/text, 0 when note-less or invalid), defaults V100/Q80",
        ),
        TopicBlock::entry(
            "strip",
            "the five-octave piano strip stays live: clicks audition their displayed pitches in SFX mode; its input band lights when the SFX entry octave lies in C0..B4; playback markers map sounding SFX voices",
        ),
        TopicBlock::entry(
            "conversion",
            "Convert to grid is exact: positive repeats expand, infinite repeats refuse with infinite repeat cannot be converted to grid; L and dotted lengths resolve to ticks and never appear in command cells; same-pitch ties merge, legato/slurs become gate commands, pitches normalize, state commands attach at their boundary or the tail; resolution 1/L is the GCD of 192 and every event boundary and voice end (1/16 for an empty SFX)",
        ),
        TopicBlock::entry(
            "tempo rules",
            "one voice: the leading T and later T command rows are editable; 2-4 voices: all share the start tempo emitted at the start of every voice, per-channel or mid-stream T cells are rejected (tempo T is not allowed in this command cell), and tempo-changing multi-voice MML is text-only (post-event tempo cannot be converted with multiple voices; start tempo T<n> differs from voice <k> T<m>)",
        ),
        TopicBlock::entry(
            "command cells",
            "free-text Pyxel state commands @ V Q O < > K Y @ENV/@VIB/@GLI selects and {..} definitions, validated before commit; notes, rests, repeats and L are rejected; T only where allowed; a command on a hold row re-articulates the pitch; an invalid commit keeps the overlay open with the error",
        ),
        TopicBlock::entry(
            "command overlay",
            "Enter commits, Esc cancels; typing/Backspace/Delete/Left/Right/Home/End edit, wrapping and scrolling show long snippets; paste inserts with line breaks turned into spaces; Ctrl/Alt shortcuts are ignored while the overlay is open",
        ),
        TopicBlock::subheading("Mode and playback"),
        TopicBlock::entry(
            "grid-synced play",
            "when the grid is synced Play sends timed voices padded with exact trailing rests to the document timed height, packs them from channel 0, skips eventless voices, starts at the cursor row (row 0 plays all), refuses with nothing to play when no voice has a Note, and highlights the playhead row in the grid and status",
        ),
        TopicBlock::entry(
            "stale/text play",
            "when the grid is stale or empty (opened before Convert, after text edits, or unrepresentable text) Play sends non-empty canonical voice texts unpadded from the start with no row offset or highlight, supports indefinite repeats and divergent tempos, and shows playing/stopped/stale without row totals",
        ),
        TopicBlock::entry(
            "loop",
            "F6 toggles loop at runtime only; in grid-synced playback Pyxel wraps to row 0 after the cursor-started pass; in stale/text playback F6 mid-play restarts the raw voices with the new flag; indefinite-repeat voices ignore the flag",
        ),
        TopicBlock::subheading("Open picker"),
        TopicBlock::entry(
            "picker keys",
            "Up/Down select (clamped at the ends), PageUp/PageDown move ten, Home/End first/last, Enter load the selected SFX (dirty guard first; Cancel returns to the picker), Esc cancel, F2 rename, Delete delete after Delete SFX <name>? with Delete / Cancel, R refresh the list",
        ),
        TopicBlock::entry(
            "picker files",
            "the picker lists <name>.bgmrat-sfx files in sfx/ sorted case-insensitively; a missing sfx/ folder lists (no saved SFX); a failed load leaves the current document untouched and surfaces the error; renames and deletes refresh the list",
        ),
        TopicBlock::subheading("Files and status"),
        TopicBlock::entry(
            "saved files",
            "sfx/<name>.bgmrat-sfx is plain JSON: format 8bit-bgm-rat-sfx, version 1 and a voices array of 1-4 Pyxel MML strings; save validates every voice and writes atomically; load validates JSON, format, version, voice count/types and each voice's MML, leaving the current state untouched on failure; unknown top-level fields are ignored",
        ),
        TopicBlock::entry(
            "names",
            "shared workspace rules with SFX wording: not empty, no leading/trailing whitespace, not . or .., no path separators, no trailing dot, at most 248 characters, no control or : * ? \" < > | characters, no reserved device names; overwriting an existing other name asks first",
        ),
        TopicBlock::entry(
            "header",
            "shows SFX, <name>.bgmrat-sfx or untitled, * when dirty, voice x/y, valid/invalid, focus neutral/text/grid, tempo (BPM, mixed or -), res (1/L or -), oct <n> and loop on/off; an invalid selected voice shows Error: voice <n>: <message>",
        ),
        TopicBlock::entry(
            "status",
            "shows the name or untitled plus dirty *, SFX <voice>/<count>, valid/invalid, playing/stopped, BPM (effective row tempo when synced, else shared, mixed or -), row <r>/<total> when synced or stale otherwise, audio state and | message; the transient message stays visible at narrow widths",
        ),
        TopicBlock::entry(
            "dirty/history",
            "Ctrl+Z/Ctrl+Y share one history for text, grid cells, commands, tempo, voices, trim and tail edits; typing runs coalesce; grid edits are atomic with regenerated MML; undo clears dirty only for a bound saved file matching the saved marker (untitled stays dirty); New/Open reset history, Save keeps it; deleting the active file leaves an untitled dirty SFX",
        ),
    ],
};
