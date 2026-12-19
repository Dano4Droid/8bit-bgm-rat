//! The SFX help topic and global SFX notes: full key/message coverage.

use super::help::{
    SFX_SUBHEADINGS, assert_no_page_ends_on_heading, flatten, normalized, trimmed, walk_pages,
};
use super::{app, open_help};

fn section<'a>(text: &'a [String], start: &str, end: &str) -> &'a [String] {
    let from = text
        .iter()
        .position(|line| line == start)
        .unwrap_or_else(|| panic!("{start} heading is rendered"));
    let to = text[from..]
        .iter()
        .position(|line| line == end)
        .map_or(text.len(), |offset| from + offset);
    &text[from..to]
}

#[test]
fn sfx_help_covers_workflow_keys_precedence_messages_and_mode_lock() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 80, 24);
    let pages = walk_pages(&mut app, 80, 24);
    assert_no_page_ends_on_heading(&pages);
    let flat = flatten(&pages);
    let text = trimmed(&flat);
    let sfx = normalized(section(&text, "SFX", "Chat"));
    let global = normalized(section(&text, "Global", "Files"));
    let files = normalized(section(&text, "Files", "Configs"));

    let mut at = 0;
    for subheading in SFX_SUBHEADINGS {
        let found = text
            .iter()
            .position(|line| line == subheading)
            .unwrap_or_else(|| panic!("SFX subheading {subheading} is rendered"));
        assert!(at < found, "SFX subheading {subheading} keeps order");
        at = found;
    }

    for binding in [
        "Ctrl+S save the active SFX",
        "Ctrl+Shift+S Save As prompt prefilled with the bound name",
        "Ctrl+N new untitled SFX",
        "Ctrl+O unbound: opens no picker; use Files to open, create, save, rename, delete or refresh saved SFX",
        "Ctrl+Z/Y undo / redo from either focus",
        "Ctrl+E export: validate every voice",
        "Ctrl+G convert all voices to the grid",
        "Ctrl+B edit the shared start tempo",
        "Ctrl+T trim the selected voice's end to the grid cursor row plus one",
        "F2 rename the active saved SFX",
        "F5 Play / Stop the active SFX",
        "F6 toggle loop at runtime",
        "F7 / F8 add an empty voice",
        "Ctrl+1..4 select an existing voice from either focus",
        "Ctrl+W closes the active SFX after the dirty guard",
        "Ctrl+Q quits after the SFX dirty guard without returning to music",
        "Tab cycle focus Neutral -> Text -> Grid -> Neutral and close the open typing undo group; Shift+Tab reverses the ring; entering SFX, New SFX and opening a saved SFX start in Neutral, switching between SFX and Files preserves the focus state, and the text-pane cursor appears only in Text focus",
        "neutral focus no key reaches the text pane or grid: printable characters, Enter, Backspace, Delete, arrows, PageUp/PageDown and Home/End are ignored; ? opens help, [ / ] cycle SFX and Files, bracketed paste is ignored, and the non-text SFX commands (F2, F5, F6, F7/F8, Ctrl+G, Ctrl+B, Ctrl+T, Ctrl+1..4, Alt+Left/Right) and document shortcuts still work; the header shows focus neutral",
        "Alt+Left/Right lower / raise the SFX entry octave O-1..O9",
        "? help opens this help in Neutral and Grid focus, and in the text pane and command overlay ? types normally; while help is open ? or Esc closes it, Up/Down or the wheel pages it, and every other key is ignored",
        "[ / ] in the text pane and command overlay they type; in Neutral and Grid focus they cycle the enabled tabs between SFX and Files, skipping greyed music tabs",
        "Enter note on a note cell Enter starts or stops playback",
        "Enter command on a command cell Enter opens the command overlay when synced",
        "Files saved SFX are listed, opened, created (N), renamed (F2), deleted (Del) and refreshed (F5) in Files",
        "Cancel stays on the originating tab; a failed load leaves the current document untouched from Files",
        "cycle focus Neutral -> Text -> Grid -> Neutral",
        "focus neutral/text/grid",
        "bracketed paste inserts multiline text with CR/CRLF normalized to LF as one undo step only on the SFX tab in Text focus or inside the command overlay, and is ignored on Files and in Neutral or Grid focus",
        "while SFX is active only SFX and Files stay enabled: every other tab, music shortcut, Configs, Chat and song API operation is blocked or greyed",
        "Close SFX to return to music",
        "not found: no song active (SFX mode)",
        "Save SFX as",
        "SFX tempo",
        "Overwrite existing SFX <name>?",
        "nothing to play",
        "nothing to export",
        "Convert to grid first (Ctrl+G)",
        "Press Enter to edit command",
        "save first",
        "infinite repeat cannot be converted to grid",
        "post-event tempo cannot be converted with multiple voices",
        "tempo T is not allowed in this command cell",
        "SFX supports at most 4 voices",
        "SFX must keep at least 1 voice",
        "export/sfx/<name>/voice-<index>.mml",
        "format 8bit-bgm-rat-sfx, version 1",
        "grid-synced playback",
        "stale/text playback",
        "F6 toggles loop at runtime only",
        "the ^ row marks the document timed height and is the next row to extend into; each voice's virtual voice-end tail cell sits in its own command column at its length row",
        "row <r>/<total> when synced or stale otherwise",
    ] {
        assert!(
            sfx.contains(binding),
            "SFX help contains {binding:?}: {sfx}"
        );
    }
    for binding in [
        "while SFX is active only SFX and Files are enabled and other tabs show Close SFX to return to music without switching",
        "in music mode SFX is greyed and clicking it shows Open or create an SFX in Files",
        "on the SFX tab cycle focus Neutral -> Text -> Grid -> Neutral (Shift+Tab reverses)",
        "in Neutral no key reaches the text pane or grid and paste is ignored",
        "in Text focus printable keys including ? [ ] type and paste inserts",
        "Ctrl+O unbound: opens no picker in SFX or Files mode",
        "in the SFX Text focus pane ? types, while in Neutral and Grid focus ? opens help",
        "Ctrl+S save the active document",
        "SFX mode one active document: SFX is entered from Files with New SFX or by opening a saved SFX row (dirty guard first); every entry and New SFX or Open starts in Neutral focus, while active only SFX and Files stay enabled",
    ] {
        assert!(
            global.contains(binding),
            "Global help contains {binding:?}: {global}"
        );
    }
    for binding in [
        "table songs first, then saved SFX, each group sorted case-insensitively by name",
        "columns name | kind | BPM | bars | patterns | modified",
        "kind is song or sfx and SFX rows show - for BPM, bars and patterns",
        "n new song (dirty guard on the active document; opens on the Song tab)",
        "N new untitled SFX (dirty guard on the active document; opens on the SFX tab in Neutral focus)",
        "Enter open the selected song or saved SFX (dirty guard on the active document; activates its tab; SFX starts in Neutral focus)",
        "F2 rename the selected song or saved SFX file",
        "Del delete the selected song or saved SFX file after a confirmation",
        "F5 refresh the song and SFX lists",
        "? / [ ] open help or cycle enabled tabs; while an SFX is active Files and SFX are the enabled pair",
        "Files stays enabled while only SFX and Files are enabled; greyed music tabs show Close SFX to return to music, switching tabs preserves the SFX focus state, and the status line keeps describing the active SFX document",
    ] {
        assert!(
            files.contains(binding),
            "Files help contains {binding:?}: {files}"
        );
    }
}

#[test]
fn sfx_help_wraps_whole_at_narrow_widths() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 50, 30);
    let flat = flatten(&walk_pages(&mut app, 50, 30));
    let text = trimmed(&flat);
    let sfx = normalized(section(&text, "SFX", "Chat"));
    for binding in [
        "Ctrl+G convert all voices to the grid",
        "F5 Play / Stop the active SFX",
        "? help opens this help in Neutral and Grid focus",
        "Close SFX to return to music",
        "not found: no song active (SFX mode)",
    ] {
        assert!(
            sfx.contains(binding),
            "narrow SFX help keeps {binding:?} whole"
        );
    }
    assert!(flat.iter().any(|line| line.trim() == "SFX"));
}
