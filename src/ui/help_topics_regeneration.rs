//! The Regeneration overlay help topic: pool-pattern and arrangement-slot targets.

use super::help_blocks::{Topic, TopicBlock};

pub const REGENERATION_TOPIC: Topic = Topic {
    title: "Regeneration",
    blocks: &[
        TopicBlock::entry(
            "open",
            "on the Song page with the pool focused, r or the Regenerate action button opens the full-screen keyboard-only overlay for the selected pool pattern; its fixed title is Regeneration — pattern <id> (<name>)",
        ),
        TopicBlock::entry(
            "tracker target",
            "on the tracker, Ctrl+E opens the overlay for the current pattern with the fixed pattern title, prefilled from that pattern's retained settings; while the overlay is open the tracker Ctrl+R and Ctrl+E are inert",
        ),
        TopicBlock::entry(
            "retained settings",
            "Esc or Close on a tracker overlay stores its seed, keep seed, explicitly set overrides and freeze selection in memory for the current pattern (preview is never retained); Esc keeps those values for Ctrl+R rather than resetting them, and reopening prefills them; Ctrl+R applies the retained form verbatim. They survive quick regenerations, edits and undo/redo while that pattern stays open, and clear on tracker close, another pattern, an undo/redo clamp to a different pattern, or song replacement/open/new; Song-tab overlays always start fresh and never write them and discard their form on close",
        ),
        TopicBlock::entry(
            "quick keys",
            "plain Ctrl+R uses the retained form verbatim: an explicit retained seed is sent with keep_seed false; a blank retained seed uses the retained keep seed toggle (off next seed, on stored seed); retained overrides and freeze are always included; with no retained form Ctrl+R uses a new seed, no overrides and empty freeze; Ctrl+Shift+R is ignored in the tracker with no action or status",
        ),
        TopicBlock::entry(
            "arrangement target",
            "on the Song page with the arrangement focused, r or the arrangement's Regenerate action button opens the same overlay for the selected slot; its fixed title is Regeneration — slot <n> (<name>) and it captures the source pattern id occupying that slot",
        ),
        TopicBlock::entry(
            "slot commit",
            "preview and commit use the shared arrangement-slot regeneration operation: a slot that uniquely references its pattern regenerates it in place; a shared source appends a <name>* clone at max id + 1 and repoints only that slot, then pool selection moves to the new clone while arrangement selection stays on the slot",
        ),
        TopicBlock::entry(
            "stale target",
            "if undo/redo or another document change removes the captured pattern or changes the slot's pattern, preview/commit show an inline validation error and change nothing",
        ),
        TopicBlock::entry(
            "close",
            "Esc or the Close action closes with no song side effects and restores the previous screen and selection; on a tracker overlay it keeps the entered values for Ctrl+R without regenerating, while Song-page overlays discard them; while open the overlay owns content input (Song keys and tracker/generator shortcuts are inert) and has no mouse actions",
        ),
        TopicBlock::entry(
            "Up/Down",
            "move between field and action rows, wrapping with auto-scroll",
        ),
        TopicBlock::entry(
            "Left/Right",
            "cycle enumerated/optional rows backward/forward, including the unchanged sentinel; toggle booleans",
        ),
        TopicBlock::entry(
            "Enter",
            "toggle boolean and freeze rows and run the selected action row",
        ),
        TopicBlock::entry(
            "seed",
            "digits append decimal digits; Backspace removes the last digit and clears to blank; Delete clears; an overflowing u64 shows an inline error and keeps the previous value",
        ),
        TopicBlock::entry(
            "Ctrl+S",
            "toggle the seed at the pattern's existing seed (origin seed when present, otherwise the song generator seed): a blank or different seed row is filled with it, and pressing Ctrl+S again while the row holds it clears the row to blank; works on Song and Tracker overlays and pattern and arrangement-slot targets; the filled seed behaves like a typed explicit seed and clears stale preview/error feedback; plain Ctrl+S is routed here before global save and never saves, opens Save As or dirties the song, while Ctrl+Shift+S and uppercase Control+S keep the global save/Save As path",
        ),
        TopicBlock::entry(
            "seed/keep seed",
            "blank seed renders (blank) and sends seed None with keep seed off (next seed) or on (keep current); an explicit seed renders (seed set) on keep seed, disables it and sends seed Some(value) with keep_seed false; no conflicting pair is emitted",
        ),
        TopicBlock::entry(
            "overrides",
            "bass, drums, bass quantize, melody tone, sub tone, lowest note, density, use 16ths, transpose, default layout, bass row and drums row start unchanged and cycle the generator-form domains, unchanged first; only explicitly set fields are sent; Backspace/Delete resets to unchanged",
        ),
        TopicBlock::entry(
            "baseline column",
            "an aligned header line labels the editable value column and the read-only when not overridden column; every override row shows the value regeneration would inherit if left unchanged (origin params and rows for a pattern with an origin, otherwise song generator params with basic rows; default layout is the stored pattern layout or else the baseline params layout) using the same formatting as editable values, even while overridden; seed, keep seed, freeze and action rows leave the baseline blank; the baseline column is dimmed and arrangement-slot targets use the slot's current source pattern, leaving baselines blank when the target is missing or stale",
        ),
        TopicBlock::entry(
            "layout",
            "default layout renders with the existing layout text helper (none, sub+drums, reverb, ...)",
        ),
        TopicBlock::entry(
            "freeze",
            "freeze melody, freeze bass, freeze sub, freeze drums, freeze reverb, freeze timing and freeze channel 1-4 render [ ]/[x]; Enter toggles and Backspace/Delete unselects; selected tokens are sent in row order and duplicate/alias validation errors show inline and change nothing",
        ),
        TopicBlock::entry(
            "Preview candidate",
            "dry-run with the current form; renders Preview — seed <seed> with melody onsets/pitches, bass/sub/drums onsets and warnings (semicolon-joined or none); takes no snapshot, marks nothing dirty, changes no playback and never replaces retained generation warnings",
        ),
        TopicBlock::entry(
            "Commit regeneration",
            "commits through the existing pattern-regeneration operation and keeps the overlay open with Committed — <summary> plus the candidate stats/warnings; success takes one snapshot, marks dirty, applies playback-stop rules and keeps pool selection on the pattern; validation refusal changes nothing and takes no snapshot",
        ),
        TopicBlock::entry(
            "edit",
            "editing any field clears the inline error and the prior preview/commit result block",
        ),
    ],
};
