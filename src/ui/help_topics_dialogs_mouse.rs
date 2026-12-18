//! The Dialogs and Mouse help topics.

use super::help_blocks::{Topic, TopicBlock};

/// The Dialogs topic: the dirty prompt, confirmations and text prompts.
pub const DIALOGS_TOPIC: Topic = Topic {
    title: "Dialogs",
    blocks: &[
        TopicBlock::entry(
            "input",
            "dialogs capture all input; mouse clicks do nothing while one is open",
        ),
        TopicBlock::subheading("Dirty prompt"),
        TopicBlock::entry("focus", "Save / Discard / Cancel starts on Cancel"),
        TopicBlock::entry("Left/Right", "move the selection"),
        TopicBlock::entry(
            "Tab/Shift+Tab",
            "move the selection (Tab wraps forward; Shift+Tab stops at the first option)",
        ),
        TopicBlock::entry("Enter", "confirm the focused choice"),
        TopicBlock::entry("Esc", "cancel and stay"),
        TopicBlock::entry(
            "Save",
            "with no filename yet, opens the Save As prompt first",
        ),
        TopicBlock::subheading("Confirmations"),
        TopicBlock::entry("options", "Delete / Cancel, or Generate / Cancel"),
        TopicBlock::entry("focus", "starts on the last option (Cancel)"),
        TopicBlock::entry("Left/Right", "move the selection"),
        TopicBlock::entry(
            "Tab/Shift+Tab",
            "move the selection (Tab wraps forward; Shift+Tab stops at the first option)",
        ),
        TopicBlock::entry("Enter", "confirm the focused choice"),
        TopicBlock::entry("Esc", "cancel (the last option)"),
        TopicBlock::subheading("Text prompts"),
        TopicBlock::entry("type", "printable characters insert at the cursor"),
        TopicBlock::entry("Backspace", "delete before the cursor"),
        TopicBlock::entry("Delete", "delete at the cursor"),
        TopicBlock::entry("Left/Right", "move the cursor"),
        TopicBlock::entry("Home/End", "jump to the start or end of the text"),
        TopicBlock::entry("Enter", "commit the trimmed text"),
        TopicBlock::entry("Esc", "cancel the prompt"),
        TopicBlock::entry(
            "error",
            "a failed action keeps the dialog open with an inline error (empty name, name taken, or a failed save/rename)",
        ),
    ],
};

/// The Mouse topic: clicks, wheel, dragging, the strip and blocking tiers.
pub const MOUSE_TOPIC: Topic = Topic {
    title: "Mouse",
    blocks: &[
        TopicBlock::entry("click", "a tab label switches to that tab"),
        TopicBlock::entry(
            "click",
            "a list row selects it; a button runs it; a form row focuses it",
        ),
        TopicBlock::entry(
            "click",
            "a pool or arrangement row selects it and focuses that pane",
        ),
        TopicBlock::entry(
            "click",
            "library: sub-tab, item, field, cell and action clicks switch, select, focus, cycle and run",
        ),
        TopicBlock::entry(
            "click",
            "a Bass, Drums or Rhythms cell cycles its value; a chord role cell cycles its role",
        ),
        TopicBlock::entry(
            "right-click",
            "clear a Bass, Drums or Rhythms library cell to a hold",
        ),
        TopicBlock::entry(
            "wheel",
            "over the Songs and Configs tables moves the selection by three rows; over help, pages backward / forward one page",
        ),
        TopicBlock::entry(
            "drag S/E",
            "drag the play-range handles to move the range ends (dragging while playing stops playback)",
        ),
        TopicBlock::entry(
            "S/E tie",
            "when S and E overlap on one cell, dragging left moves S and right moves E, so a collapsed range drags back open",
        ),
        TopicBlock::entry(
            "strip key",
            "click a sharp or white key to audition it; strip clicks never write a note",
        ),
        TopicBlock::entry(
            "<< / >>",
            "click a strip octave arrow to shift the input octave (clamped 0-4)",
        ),
        TopicBlock::entry(
            "dialog/info/warnings",
            "dialogs, the pattern-info popup and the Warnings popup block page input; the strip and tab clicks stay live for dialogs",
        ),
        TopicBlock::entry(
            "overlay",
            "tracker, generator, regeneration and help block content and tab clicks; the strip stays live (audition, octave arrows, an active range drag)",
        ),
    ],
};
