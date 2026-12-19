//! The `?` help overlay: a content-area keymap pager.
//!
//! The body is the ordered topic data in [`TOPICS`]; [`super::help_blocks`]
//! renders it for a width and [`super::help_pager`] flows it into pages for
//! the current content rectangle. It is a registry screen, so the
//! whole-shell render test exercises it like any tab and the strip stays
//! visible beneath it.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::{Block, Paragraph};

use super::App;
use super::help_blocks::{Topic, TopicBlock};
use super::help_pager::pages;
use super::mouse::{ListId, MouseAction};

const TOPICS: &[Topic] = &[
    Topic {
        title: "Global",
        blocks: &[
            TopicBlock::entry(
                "[ / ]",
                "previous / next enabled tab; greyed tabs are skipped and never switch; on the SFX tab they cycle SFX and Files in Neutral and Grid focus, while Text focus types them",
            ),
            TopicBlock::entry(
                "Tab",
                "on the SFX tab cycle focus Neutral -> Text -> Grid -> Neutral (Shift+Tab reverses); in Neutral no key reaches the text pane or grid and paste is ignored, in Text focus printable keys including ? [ ] type and paste inserts, and in Grid focus tracker keys work while ? opens help and [ / ] cycle the enabled tabs",
            ),
            TopicBlock::entry(
                "greyed tabs",
                "in music mode SFX is greyed and clicking it shows Open or create an SFX in Files; while SFX is active only SFX and Files are enabled and other tabs show Close SFX to return to music without switching",
            ),
            TopicBlock::entry(
                "Ctrl+O",
                "unbound: opens no picker in SFX or Files mode; manage saved SFX in Files with New SFX, Open, Rename, Delete and Refresh",
            ),
            TopicBlock::entry(
                "?",
                "toggle this help; in the SFX Text focus pane ? types, while in Neutral and Grid focus ? opens help",
            ),
            TopicBlock::entry(
                "Up/Down / wheel",
                "page backward / forward while help is open",
            ),
            TopicBlock::entry("Esc", "close an overlay or dialog"),
            TopicBlock::entry(
                "Ctrl+S",
                "save the active document (the song or SFX; works on both SFX and Files tabs while an SFX is active); while the Regeneration overlay is open, plain Ctrl+S toggles the seed at the pattern's existing seed instead and never saves",
            ),
            TopicBlock::entry("Ctrl+Shift+S", "save as the active document"),
            TopicBlock::entry(
                "Ctrl+N",
                "follows the active document: a new song on the Song tab in music mode, or a new SFX on the SFX tab while an SFX is active",
            ),
            TopicBlock::entry("Ctrl+Q", "quit, guarding the active song or SFX"),
            TopicBlock::entry("Ctrl+Z", "undo the active document"),
            TopicBlock::entry("Ctrl+Y", "redo the active document"),
            TopicBlock::entry(
                "Alt+Left/Right",
                "input octave in music mode; on the SFX tab it shifts the SFX entry octave",
            ),
            TopicBlock::entry(
                "SFX mode",
                "one active document: SFX is entered from Files with New SFX or by opening a saved SFX row (dirty guard first); every entry and New SFX or Open starts in Neutral focus, while active only SFX and Files stay enabled, Files keeps its page keys and shows the active SFX status, other tabs are greyed and show Close SFX to return to music, and Ctrl+W closes SFX; see the SFX topic",
            ),
        ],
    },
    Topic {
        title: "Files",
        blocks: &[
            TopicBlock::entry(
                "table",
                "songs first, then saved SFX, each group sorted case-insensitively by name; columns name | kind | BPM | bars | patterns | modified; kind is song or sfx and SFX rows show - for BPM, bars and patterns",
            ),
            TopicBlock::entry("Up/Down", "move the selection"),
            TopicBlock::entry("PageUp/PageDown", "move the selection by ten"),
            TopicBlock::entry("Home/End", "first or last selection"),
            TopicBlock::entry(
                "Enter",
                "open the selected song or saved SFX (dirty guard on the active document; activates its tab; SFX starts in Neutral focus)",
            ),
            TopicBlock::entry(
                "n",
                "new song (dirty guard on the active document; opens on the Song tab)",
            ),
            TopicBlock::entry(
                "N",
                "new untitled SFX (dirty guard on the active document; opens on the SFX tab in Neutral focus)",
            ),
            TopicBlock::entry("F2", "rename the selected song or saved SFX file"),
            TopicBlock::entry(
                "Del",
                "delete the selected song or saved SFX file after a confirmation",
            ),
            TopicBlock::entry("F5", "refresh the song and SFX lists"),
            TopicBlock::entry(
                "? / [ ]",
                "open help or cycle enabled tabs; while an SFX is active Files and SFX are the enabled pair",
            ),
            TopicBlock::entry(
                "SFX active",
                "Files stays enabled while only SFX and Files are enabled; greyed music tabs show Close SFX to return to music, switching tabs preserves the SFX focus state, and the status line keeps describing the active SFX document",
            ),
        ],
    },
    Topic {
        title: "Configs",
        blocks: &[
            TopicBlock::entry("Up/Down", "move the selection"),
            TopicBlock::entry("PageUp/PageDown", "move the selection by ten"),
            TopicBlock::entry("Home/End", "first or last selection"),
            TopicBlock::entry("n", "create a new template from the built-ins"),
            TopicBlock::entry("s", "save the open song's library to the selected template"),
            TopicBlock::entry(
                "a",
                "apply the selected template's library to the open song",
            ),
            TopicBlock::entry(
                "patterns exist",
                "Apply refused when progressions would change; clear the pool first (status line)",
            ),
            TopicBlock::entry("F2", "rename the selected template file"),
            TopicBlock::entry("Del", "delete the selected template file"),
            TopicBlock::entry("F5", "refresh the template list"),
        ],
    },
    Topic {
        title: "Song",
        blocks: &[
            TopicBlock::entry("Up/Down", "move the selection in the focused pane"),
            TopicBlock::entry("PageUp/PageDown", "move the selection by ten"),
            TopicBlock::entry("Home/End", "first or last selection"),
            TopicBlock::entry("Tab", "switch between the pool and the arrangement"),
            TopicBlock::entry("Enter", "open the selected pattern or slot in the tracker"),
            TopicBlock::entry("Space", "start or stop playback of the play range"),
            TopicBlock::entry("l", "toggle looping"),
            TopicBlock::entry(
                "t / Shift+T",
                "cycle the song-default BPM up / down through the eight tempos (wraps); stops song playback if playing",
            ),
            TopicBlock::entry(
                "status",
                "beside the BPM the estimated play-range duration shows as ~m:ss from the shared duration measurement (timing overrides included); omitted when there is no measurable play range",
            ),
            TopicBlock::entry(
                "header",
                "the first line shows BPM <n>, the song-default BPM the shortcut cycles",
            ),
            TopicBlock::entry("g", "open the generator for the whole song"),
            TopicBlock::entry("Shift+G", "open the generator for one pattern"),
            TopicBlock::entry(
                "Apply",
                "a Library preset's Apply opens the generator for the whole song",
            ),
            TopicBlock::entry("e", "go to the Export tab"),
            TopicBlock::entry(
                "Ctrl+Left/Right",
                "set the play-range start or end at the cursor slot",
            ),
            TopicBlock::entry(
                "Ctrl+Up/Down",
                "move the focused pattern or slot up or down",
            ),
            TopicBlock::entry(
                "Ctrl+Shift+Backspace",
                "reset the play range to the whole arrangement",
            ),
            TopicBlock::subheading("Pool"),
            TopicBlock::entry(
                "Generate",
                "the pool's Generate button opens the generator for one pattern",
            ),
            TopicBlock::entry(
                "r / Regenerate",
                "open the Regeneration overlay for the selected pool pattern",
            ),
            TopicBlock::entry("F2", "rename the selected pool pattern"),
            TopicBlock::entry("i", "pattern info popup"),
            TopicBlock::entry(
                "w",
                "the read-only Warnings popup: live Analysis warnings plus the retained Latest generation warnings; Esc/w closes it and editing stays unblocked",
            ),
            TopicBlock::entry(
                "warnings",
                "warned pool rows show a ! on their label; a loop seam adds a loop seam: line to the header; a Generate song with warnings shows its count on the status line; warnings never block or fix anything",
            ),
            TopicBlock::entry("b", "toggle the bass regen row; regenerate applies it"),
            TopicBlock::entry("d", "toggle the drums regen row; regenerate applies it"),
            TopicBlock::entry("c", "copy the selected pool pattern"),
            TopicBlock::entry("n", "append a new empty pattern"),
            TopicBlock::entry("Del", "delete the selected pool pattern"),
            TopicBlock::subheading("Arrangement"),
            TopicBlock::entry(
                "r / Regenerate",
                "open the Regeneration overlay for the selected arrangement slot",
            ),
            TopicBlock::entry("p", "replace the reference at the arrangement cursor"),
            TopicBlock::entry(
                "Shift+P",
                "insert the pool pattern at the arrangement cursor",
            ),
            TopicBlock::entry("d", "duplicate the focused arrangement slot (reference)"),
            TopicBlock::entry(
                "Shift+D",
                "duplicate the focused arrangement slot as a new pool pattern",
            ),
            TopicBlock::entry("Del", "remove the focused arrangement slot"),
        ],
    },
    super::help_topics::LIBRARY_TOPIC,
    super::help_topics::EXPORT_TOPIC,
    super::help_topics_sfx::SFX_TOPIC,
    super::help_topics::CHAT_TOPIC,
    super::help_topics_overlays::TRACKER_TOPIC,
    super::help_topics_overlays::POPUPS_TOPIC,
    super::help_topics_overlays::GENERATOR_TOPIC,
    super::help_topics_regeneration::REGENERATION_TOPIC,
    super::help_topics_dialogs_mouse::DIALOGS_TOPIC,
    super::help_topics_dialogs_mouse::MOUSE_TOPIC,
];

/// Draw the help content, recomputing pagination for this frame's rectangle
/// and clamping the stored page when a resize shrank the page count.
pub fn draw(app: &mut App, frame: &mut Frame, area: Rect) {
    let inner_width = usize::from(area.width.saturating_sub(2));
    let inner_height = usize::from(area.height.saturating_sub(2));
    let pages = pages(TOPICS, inner_width, inner_height);
    let page_count = pages.len().max(1);
    if app.help_page >= page_count {
        app.help_page = page_count - 1;
    }
    app.help_page_count = page_count;
    let title = if page_count == 1 {
        "Help — keymap".to_owned()
    } else {
        format!(
            "Help — keymap ({}/{}) · ↑/↓ pages",
            app.help_page + 1,
            page_count
        )
    };
    let lines: &[String] = pages.get(app.help_page).map_or(&[], Vec::as_slice);
    frame.render_widget(
        Paragraph::new(lines.join("\n")).block(Block::bordered().title(title)),
        area,
    );
    // Registered over the content area so the wheel pages help instead of
    // scrolling any list drawn beneath it; the strip keeps its own targets.
    app.mouse.push(area, MouseAction::Scroll(ListId::Help));
}
