//! The Tracker, Popups and Generator help topics, kept out of
//! [`super::help`] so the overlay module stays a drawer and each topic group
//! owns its own data.
//!
//! Entries are hand-authored from the README key contract and the current
//! tracker and generator handlers; no binding is invented here.

use super::help_blocks::{Topic, TopicBlock};

/// The Tracker topic: cursor, entry, ranges, playback and pattern actions.
pub const TRACKER_TOPIC: Topic = Topic {
    title: "Tracker",
    blocks: &[
        TopicBlock::entry("Esc", "close the tracker"),
        TopicBlock::entry(
            "header",
            "tempo <bpm> bpm <meter> 1/<step> is the effective timing at the cursor; (song <bpm>) appears only when the effective speed differs from the song-default speed",
        ),
        TopicBlock::entry(
            "timing",
            "per-pattern: each arrangement slot starts from the song defaults; a pattern's timing overrides affect only its own steps",
        ),
        TopicBlock::entry(
            "Left/Right",
            "move between the control block and the lane columns (wrapping)",
        ),
        TopicBlock::entry(
            "Up/Down",
            "move between steps (wrapping through the pad row)",
        ),
        TopicBlock::entry("Ctrl+Up/Down", "jump to the bar start"),
        TopicBlock::entry(
            "note keys",
            "c f v g b n j m k , l . write the one-octave palette in the input octave and advance",
        ),
        TopicBlock::entry(
            "note keys",
            "on the control block they only audition the note; on the drums lane only b, c and f write (as drum keys)",
        ),
        TopicBlock::entry(
            "1-F",
            "on the drums lane: write that drum key and preview it",
        ),
        TopicBlock::entry("1-F", "on the control block: preview that instrument"),
        TopicBlock::entry(
            "Space",
            "on a lane write a hold and advance; on the control block only advance",
        ),
        TopicBlock::entry("-/r/R", "write a rest and advance on a lane"),
        TopicBlock::entry(
            "Backspace",
            "clear the cursor cell, or the step timing on the control block including step 0 (wrapping up to the pad row), and move up; deletes the anchored block when a range is set (anchored deletion preserves step-0 timing)",
        ),
        TopicBlock::entry(
            "o / i",
            "transpose the selection up / down, clamped to the keyboard",
        ),
        TopicBlock::entry("Ctrl+O/I", "transpose up / down (aliases of o / i)"),
        TopicBlock::entry("F8/Shift+S", "start or clear a range anchor"),
        TopicBlock::entry(
            "Enter",
            "start or stop the one-pattern loop; stopping snaps the cursor to the last row played",
        ),
        TopicBlock::entry(
            "Ctrl+Enter",
            "toggle the << play-start row; playback loops from it, never later than the cursor",
        ),
        TopicBlock::entry("Ctrl+C", "copy the current block"),
        TopicBlock::entry(
            "Ctrl+V",
            "paste at the cursor (refused when it would leave the grid or the lane columns)",
        ),
        TopicBlock::entry(
            "Ctrl+R",
            "regenerate the current pattern using its retained Regeneration form verbatim: an explicit retained seed is sent as-is (keep seed off), a blank retained seed uses the retained keep seed toggle (off next seed, on stored seed), and retained overrides and freeze always apply; with no retained form it uses a new seed, no overrides and no freeze; Ctrl+Shift+R is ignored in the tracker with no action or status",
        ),
        TopicBlock::entry(
            "Ctrl+E",
            "open the Regeneration overlay for the current pattern, prefilled with that pattern's retained settings; Esc or Close keeps the entered seed, keep seed, overrides and freeze for Ctrl+R without regenerating",
        ),
        TopicBlock::entry("Ctrl+B", "rebuild the accompaniment, keeping the melody"),
        TopicBlock::entry("Ctrl+Z/Y", "undo / redo"),
        TopicBlock::entry(
            "Ctrl+K",
            "open the chord-span editor (refused while playing)",
        ),
        TopicBlock::entry("Tab", "open the tone editor for the cursor lane"),
        TopicBlock::entry(";/@", "open the params popup"),
        TopicBlock::entry(
            "while playing",
            "refused: note, drum and rest writes while playback runs; stop first",
        ),
    ],
};

/// The Popups topic: pattern info, tone editor, params and chord-span editor.
pub const POPUPS_TOPIC: Topic = Topic {
    title: "Popups",
    blocks: &[
        TopicBlock::subheading("Pattern info"),
        TopicBlock::entry("i / Info", "open for the selected pool pattern"),
        TopicBlock::entry(
            "no edits",
            "read-only: origin, seed, progression, entry, preset, timing; no dirty flag",
        ),
        TopicBlock::entry(
            "entry",
            "after progression: entry <n> for one stored entry, entries <n>, <m> for several (1-based), entry unknown when none stored, the progression is missing, or an index is out of range; stored, never inferred",
        ),
        TopicBlock::entry(
            "regen row",
            "on the bass/drums lines: basic|final; regenerate applies it",
        ),
        TopicBlock::entry(
            "effective tempo",
            "always shown for step 0 as effective tempo <bpm> bpm <meter> 1/<step>, for generated and hand-made patterns alike; the origin speed, meter and step lines stay as generation provenance",
        ),
        TopicBlock::entry("Esc/Enter/i", "close the popup"),
        TopicBlock::entry(
            "other input",
            "every other key and mouse event is blocked while it is open",
        ),
        TopicBlock::subheading("Warnings"),
        TopicBlock::entry("w", "open on the Song tab for the whole song"),
        TopicBlock::entry(
            "Analysis",
            "the live shared-analysis warnings: one line per warned pattern in its exact warning wording, then the loop-seam line when one is found",
        ),
        TopicBlock::entry(
            "Latest generation",
            "the most recent warning-bearing Generate song, pattern regeneration or arrangement-slot regeneration's warnings, kept until the next such result or a song replacement/undo/redo; an empty list shows none",
        ),
        TopicBlock::entry("No warnings", "shown alone when both sections are empty"),
        TopicBlock::entry(
            "no edits",
            "read-only: no snapshot, no dirty flag, no blocking and no auto-fix",
        ),
        TopicBlock::entry("Esc/w", "close the popup; editing stays unblocked"),
        TopicBlock::subheading("Tone editor"),
        TopicBlock::entry(
            "Tab",
            "open on the cursor lane's effective tone (name, wave, attack, decay, sustain, release, vibrato)",
        ),
        TopicBlock::entry("Up/Down", "move between rows (wrapping)"),
        TopicBlock::entry(
            "Left/Right",
            "on name cycle the tone; on wave cycle the wave; on numeric rows adjust the value",
        ),
        TopicBlock::entry(
            "type",
            "edit the name row (letters, digits, space, - and _)",
        ),
        TopicBlock::entry("digits", "accumulate a number on the numeric rows"),
        TopicBlock::entry(
            "Backspace",
            "erase a name character, reset the wave to pulse, or zero a numeric value",
        ),
        TopicBlock::entry("wave/ADSR", "wave and numeric changes re-audition the tone"),
        TopicBlock::entry("Tab/Esc", "close the tone editor"),
        TopicBlock::subheading("Params"),
        TopicBlock::entry(";/@", "open the params popup"),
        TopicBlock::entry(
            "Up/Down",
            "choose a row (wrapping): speed, beat, step, layout on the control block; tone, volume, gate on a lane",
        ),
        TopicBlock::entry("Left/Right", "adjust the focused row"),
        TopicBlock::entry(
            "digits",
            "on lane rows type a tone id (checked against the library) or a volume (max 7) or gate (max 16)",
        ),
        TopicBlock::entry(
            "Backspace",
            "clear the focused row's override to inherit the song default (control-block step-0 speed, beat and step included)",
        ),
        TopicBlock::entry("beat", "can only change on a bar start; refused elsewhere"),
        TopicBlock::entry(
            "layout",
            "sets the pattern's layout override and refreshes the lanes",
        ),
        TopicBlock::entry("Tab", "switch to the tone editor"),
        TopicBlock::entry("Esc/Enter/;/@", "close the popup"),
        TopicBlock::entry(
            "overrides",
            "writes per-step overrides only, never the song defaults; one undo snapshot per session",
        ),
        TopicBlock::subheading("Chord-span editor"),
        TopicBlock::entry(
            "Ctrl+K",
            "open for the tracker's pattern (refused while playing)",
        ),
        TopicBlock::entry(
            "Up/Down",
            "move between the span rows and the chord, entry and step fields (wrapping)",
        ),
        TopicBlock::entry(
            "Left/Right",
            "cycle the focused field (step wraps 0-15); does nothing on a span row",
        ),
        TopicBlock::entry(
            "w",
            "write a span at the chosen step from the chosen progression entry, replacing any span; spans and entries show the shared chord symbol",
        ),
        TopicBlock::entry(
            "w",
            "on a pattern with no spans, a write above step 0 creates only the step-0 span first",
        ),
        TopicBlock::entry(
            "Del",
            "delete the highlighted span; the step-0 span is refused while other spans exist, and deleting the sole span empties the list",
        ),
        TopicBlock::entry("Esc/Tab", "close the popup"),
        TopicBlock::entry(
            "spans only",
            "span edits never rewrite steps or touch playback/export; they only affect the next regenerate or rebuild",
        ),
    ],
};

/// The Generator topic: the form, its actions and the pattern shortcuts.
pub const GENERATOR_TOPIC: Topic = Topic {
    title: "Generator",
    blocks: &[
        TopicBlock::entry(
            "target",
            "the field rows and actions differ by target; each form shows only the rows and actions its generation reads",
        ),
        TopicBlock::entry(
            "preset",
            "a preset also sets song-level values the pattern form does not use",
        ),
        TopicBlock::entry("Up/Down", "move between rows (wrapping)"),
        TopicBlock::entry("Left/Right", "cycle enumerated rows and toggle booleans"),
        TopicBlock::entry("Enter", "toggle a boolean row"),
        TopicBlock::entry("Enter", "on seed: reroll a random seed"),
        TopicBlock::entry("Enter", "on transpose: commit the transpose"),
        TopicBlock::entry("Enter", "on an action row: run that action"),
        TopicBlock::entry(
            "digits",
            "type into the seed, bars or final-bar rows (bars and final bars clamped to 256)",
        ),
        TopicBlock::entry("Backspace", "zero the seed, bars or final-bar row"),
        TopicBlock::entry(
            "bass/drums final bar",
            "whole-song generation only: first bar on the final row (drums then every 4th bar); 0 = never; defaults 8/4 keep the previous rows; one-bar actions ignore them and use the pattern's stored regen rows instead",
        ),
        TopicBlock::entry(
            "seed/bars",
            "typed values stay in the form while moving between rows; Esc discards the form and the song defaults keep their seed",
        ),
        TopicBlock::entry(
            "edit",
            "editing a preset-backed field drops the preset shortcut (manual); toggling keep notes does not",
        ),
        TopicBlock::entry(
            "transpose",
            "Enter or leaving the row commits it; with keep notes on, target notes shift in place",
        ),
        TopicBlock::entry(
            "0..59",
            "a keep-notes commit is refused if a note would move outside 0..59",
        ),
        TopicBlock::entry(
            "keep notes off",
            "the transpose is only staged for the next generation",
        ),
        TopicBlock::entry(
            "Ctrl+R",
            "regenerate the selected pool pattern with a new seed, keeping its stored regen rows",
        ),
        TopicBlock::entry(
            "Ctrl+Shift+R",
            "regenerate the selected pool pattern keeping its seed and its stored regen rows",
        ),
        TopicBlock::entry(
            "Ctrl+B",
            "rebuild the selected pool pattern's accompaniment using its stored regen rows",
        ),
        TopicBlock::entry(
            "Ctrl+G",
            "run the primary action row (Generate song on the song form, Generate pattern on the pattern form)",
        ),
        TopicBlock::entry(
            "Esc",
            "close the overlay without generating; the form is discarded",
        ),
        TopicBlock::subheading("Song form"),
        TopicBlock::entry(
            "rows",
            "preset, seed, bars, share identical, transpose, keep notes, chord progression, tempo, meter, step note, bass, bass quantize, bass final bar, drums, drums final bar, melody tone, sub tone, lowest note, density, use 16ths, default layout; action: Generate song",
        ),
        TopicBlock::entry(
            "Generate song",
            "replace the pool and arrangement; confirm first when the pool is not empty; the form becomes the song defaults",
        ),
        TopicBlock::subheading("Pattern form"),
        TopicBlock::entry(
            "rows",
            "preset, seed, transpose, keep notes, pattern chord, pattern entry, tempo, meter, step note, bass, bass quantize, drums, melody tone, sub tone, lowest note, density, use 16ths, default layout; actions: Generate pattern, Rebuild accompaniment",
        ),
        TopicBlock::entry(
            "Generate pattern",
            "generate one bar from the pattern chord and entry, inserted after the selected pool pattern with an arrangement reference; records basic regen rows for both lanes",
        ),
        TopicBlock::entry(
            "Rebuild",
            "Rebuild accompaniment: keep the selected pattern's melody and re-roll the rest, using the stored bass/drums regen rows",
        ),
    ],
};
