//! The Library, Export and Chat help topics, kept out of [`super::help`] so
//! the overlay module stays a drawer and each topic group owns its own data.
//!
//! Entries are hand-authored from the README key contract and the current
//! Library, Export and Chat handlers; no binding is invented here.

use super::help_blocks::{Topic, TopicBlock};

/// The Library topic: every surface and sub-editor of the Library tab.
pub const LIBRARY_TOPIC: Topic = Topic {
    title: "Library",
    blocks: &[
        TopicBlock::subheading("Focus"),
        TopicBlock::entry("Tab", "cycle focus: sub-tabs, list, editor, actions"),
        TopicBlock::entry(
            "Shift+Tab",
            "cycle focus backward through the four surfaces",
        ),
        TopicBlock::entry("no song", "Library is read-only: focus and sub-tabs only"),
        TopicBlock::subheading("Sub-tabs"),
        TopicBlock::entry(
            "Shift+[ / Shift+]",
            "previous / next sub-tab from any focus",
        ),
        TopicBlock::entry("Down/Enter", "move focus to the list"),
        TopicBlock::entry("Up", "move focus to the actions"),
        TopicBlock::entry("click", "a sub-tab label switches to that sub-tab"),
        TopicBlock::subheading("Lists"),
        TopicBlock::entry("Up/Down", "move the selection"),
        TopicBlock::entry("PageUp/PageDown", "move the selection by ten"),
        TopicBlock::entry("Home/End", "first or last selection"),
        TopicBlock::entry("Enter", "move focus to the editor"),
        TopicBlock::entry("a", "add an item with defaults"),
        TopicBlock::entry("F2", "rename: focus the name row in the editor"),
        TopicBlock::entry("Del", "delete the selected item (refused while referenced)"),
        TopicBlock::entry("Left", "return focus to the sub-tabs"),
        TopicBlock::entry("Right", "move focus to the editor"),
        TopicBlock::entry("Ctrl+Up/Down", "reorder the selected item"),
        TopicBlock::entry("click", "a row selects it and focuses the list"),
        TopicBlock::subheading("Editor"),
        TopicBlock::entry("click", "a form row focuses it in the editor"),
        TopicBlock::entry(
            "type",
            "insert into a name row (letters, digits, space, - and _)",
        ),
        TopicBlock::entry("Backspace", "delete before the cursor in a name row"),
        TopicBlock::entry("Del", "delete at the cursor in a name row"),
        TopicBlock::entry("Left/Right", "move the name-row cursor"),
        TopicBlock::entry("Home/End", "jump to the start or end of the name"),
        TopicBlock::entry("Enter", "commit the name row"),
        TopicBlock::entry("Esc", "cancel the name row, restoring the old name"),
        TopicBlock::entry("p", "toggle a one-bar preview (Bass, Drums, Rhythms)"),
        TopicBlock::subheading("Actions"),
        TopicBlock::entry("Left/Right", "select the previous / next button"),
        TopicBlock::entry("Enter/Space", "run the selected button"),
        TopicBlock::entry("Up", "move focus to the list"),
        TopicBlock::entry("Down", "move focus to the sub-tabs"),
        TopicBlock::entry("click", "a button runs it"),
        TopicBlock::entry("Add", "append a new item"),
        TopicBlock::entry("Copy", "duplicate the selection under a new id"),
        TopicBlock::entry("Delete", "delete the item (refused while referenced)"),
        TopicBlock::entry("Preview", "toggle the one-bar preview (Bass/Drums/Rhythms)"),
        TopicBlock::entry("Apply", "apply the selected preset (Presets page)"),
        TopicBlock::entry("Reset", "restore built-in entries, keeping custom items"),
        TopicBlock::entry(
            "patterns exist",
            "Reset refused when progressions would change; clear the pool first (inline error)",
        ),
        TopicBlock::subheading("Presets"),
        TopicBlock::entry("Up/Down", "move through the rows (wrapping)"),
        TopicBlock::entry("Left/Right", "cycle a field value, or toggle a boolean"),
        TopicBlock::entry("Enter", "toggle use 16ths"),
        TopicBlock::entry(
            "Apply",
            "load into the Generator without generating; opens it if closed",
        ),
        TopicBlock::subheading("Chords"),
        TopicBlock::entry(
            "patterns exist",
            "chord edits locked; clear the pattern pool first; browsing still works",
        ),
        TopicBlock::entry(
            "Up/Down",
            "move between name, bars and entries; select an entry",
        ),
        TopicBlock::entry("Enter", "on bars: start the draft, then commit it"),
        TopicBlock::entry("digits", "on bars: accumulate the draft (1-256)"),
        TopicBlock::entry("Backspace", "on bars: zero the draft"),
        TopicBlock::entry("Esc", "cancel the bars draft"),
        TopicBlock::entry(
            "bars",
            "a shrink cutting an entry or repeat span is refused",
        ),
        TopicBlock::entry(
            "Left/Right",
            "move across the columns; on a repeat kind, choose the target",
        ),
        TopicBlock::entry("a", "add an entry at the next free bar boundary"),
        TopicBlock::entry("Del", "remove the selected entry"),
        TopicBlock::entry("Enter", "on the step column: start or commit a step draft"),
        TopicBlock::entry("Enter", "on the kind column: toggle own notes or a repeat"),
        TopicBlock::entry("digits", "type into the step draft on the step column"),
        TopicBlock::entry("Esc", "cancel the step draft"),
        TopicBlock::entry("Space", "cycle a note role"),
        TopicBlock::entry("0/1/3/9", "set a role: unused, required, tone, extension"),
        TopicBlock::entry("2/r", "set the root role"),
        TopicBlock::entry("Backspace", "clear a note role, or zero the step draft"),
        TopicBlock::entry("mask", "entry rows show the shared chord symbol (Am, Dm7)"),
        TopicBlock::entry("click", "a role cell cycles its role"),
        TopicBlock::subheading("Bass"),
        TopicBlock::entry("Up/Down", "switch between the basic and final rows"),
        TopicBlock::entry(
            "Left/Right/Home/End",
            "move the column; Home/End jump to the ends",
        ),
        TopicBlock::entry("1-4", "write that scale degree and advance"),
        TopicBlock::entry("0", "write a rest and advance"),
        TopicBlock::entry("Space", "clear the cell to a hold and advance"),
        TopicBlock::entry("Backspace", "clear the cell to a hold and move left"),
        TopicBlock::entry("Ctrl+C", "copy basic over final"),
        TopicBlock::entry("click", "a cell cycles hold, degrees 1-4, rest, hold"),
        TopicBlock::entry("right-click", "clear the cell to a hold"),
        TopicBlock::entry("p", "preview the focused row (one bar, looping)"),
        TopicBlock::subheading("Drums"),
        TopicBlock::entry("Up/Down", "switch between the basic and final rows"),
        TopicBlock::entry(
            "Left/Right/Home/End",
            "move the column; Home/End jump to the ends",
        ),
        TopicBlock::entry(
            "1-F",
            "write that instrument key and advance (dead key: no-op)",
        ),
        TopicBlock::entry("0/Space", "write a hold and advance"),
        TopicBlock::entry("Backspace", "write a hold and move left"),
        TopicBlock::entry("Enter", "audition the current cell"),
        TopicBlock::entry("Ctrl+C", "copy basic over final"),
        TopicBlock::entry("click", "a cell cycles the instrument keys, then hold"),
        TopicBlock::entry("right-click", "clear the cell to a hold"),
        TopicBlock::entry("p", "preview the focused row (one bar, looping)"),
        TopicBlock::subheading("Rhythms"),
        TopicBlock::entry("Down", "from the name row to the grid; grid Up returns"),
        TopicBlock::entry(
            "Left/Right/Home/End",
            "move the column; Home/End jump to the ends",
        ),
        TopicBlock::entry("0", "write an onset and advance"),
        TopicBlock::entry("-/r", "write a rest and advance"),
        TopicBlock::entry("Space", "write a hold and advance"),
        TopicBlock::entry("Backspace", "write a hold and move left"),
        TopicBlock::entry("click", "a cell cycles hold, onset, rest, hold"),
        TopicBlock::entry("right-click", "clear the cell to a hold"),
        TopicBlock::entry("p", "preview the row (refused if step 1 is a hold)"),
        TopicBlock::subheading("Tones"),
        TopicBlock::entry("Up/Down", "move through the rows (wrapping)"),
        TopicBlock::entry("Left/Right", "cycle the wave, or adjust a numeric value"),
        TopicBlock::entry(
            "Space",
            "audition with the current strip note (wave/numeric rows)",
        ),
        TopicBlock::entry("digits", "type a number on the numeric rows"),
        TopicBlock::entry(
            "Backspace",
            "zero a numeric row, or reset the wave to pulse",
        ),
        TopicBlock::subheading("Instruments"),
        TopicBlock::entry("Up/Down", "move through the rows (wrapping)"),
        TopicBlock::entry(
            "Left/Right",
            "on key: move to the next free key; on wave: cycle it",
        ),
        TopicBlock::entry(
            "Left/Right",
            "on the sweep: select a pitch; on numeric rows: adjust",
        ),
        TopicBlock::entry(
            "1-F",
            "on key: set the key (refused if taken or referenced)",
        ),
        TopicBlock::entry("abbr/name", "the shared name editor"),
        TopicBlock::entry("+", "duplicate the focused sweep pitch after the cursor"),
        TopicBlock::entry("Del", "remove the focused pitch (one pitch always remains)"),
        TopicBlock::entry(
            "digits",
            "type a sweep pitch (0-59), or a number on numeric rows",
        ),
        TopicBlock::entry(
            "Backspace",
            "zero a numeric field or the sweep pitch; wave resets to pulse",
        ),
        TopicBlock::entry(
            "Space",
            "audition the instrument (key, wave, sweep, numeric rows)",
        ),
    ],
};

/// The Export topic: running an export and every refusal.
pub const EXPORT_TOPIC: Topic = Topic {
    title: "Export",
    blocks: &[
        TopicBlock::entry("Enter", "run the export"),
        TopicBlock::entry("click", "the Export music.json button runs the export"),
        TopicBlock::entry(
            "export/music.json",
            "the output path, written atomically (folder created if needed)",
        ),
        TopicBlock::entry("no song", "refused: open a song to export"),
        TopicBlock::entry("empty arrangement", "refused: arrangement has no slots"),
        TopicBlock::entry("empty pool", "refused: pool has no patterns"),
        TopicBlock::entry(
            "compile failure",
            "refused: the song does not compile; previous file kept",
        ),
    ],
};

/// The Chat topic: save-first gate, input/Session id/transcript
/// keys, runs, sidecar session fields, API and skill install.
pub const CHAT_TOPIC: Topic = Topic {
    title: "Chat",
    blocks: &[
        TopicBlock::entry(
            "save first",
            "disabled until the song has a saved file; dirty-but-saved stays enabled",
        ),
        TopicBlock::entry(
            "Enter",
            "send the prompt (blank ignored; over 4000 characters refused, text kept)",
        ),
        TopicBlock::entry(
            "type",
            "input focus: printable keys type, including ?, [ and ]",
        ),
        TopicBlock::entry(
            "editing",
            "Backspace/Delete erase; Left/Right/Home/End move in the input",
        ),
        TopicBlock::entry(
            "Tab",
            "cycle focus Neutral, Input, Session id, then Transcript, then back to Neutral; Shift+Tab/BackTab reverses",
        ),
        TopicBlock::entry(
            "neutral entry focus",
            "opening or switching to Chat starts Neutral: ? opens help and bare [ / ] switch tabs, while Enter and printable keys are inert; Tab enters the input",
        ),
        TopicBlock::entry(
            "Esc",
            "stop a running omp (focus stays); idle in Session id returns to the input, idle in the input moves to the transcript",
        ),
        TopicBlock::entry(
            "PageUp/PageDown",
            "scroll the transcript (from any Chat focus)",
        ),
        TopicBlock::entry("wheel", "scroll the transcript"),
        TopicBlock::entry(
            "click",
            "the input row, the Session id box or the transcript focuses that surface",
        ),
        TopicBlock::entry(
            "Session id:",
            "header box with this song's omp session id; the app generates a fresh lowercase UUID for each song conversation",
        ),
        TopicBlock::entry(
            "Session id editing",
            "draft only until a send or Ctrl+R commits it; same text keys as the input while enabled; Enter ignored (sending needs input focus); edits inert while disabled, running or unsaved",
        ),
        TopicBlock::entry(
            "empty Session id",
            "sending with an empty box generates a fresh UUID, fills the box and uses it for that run",
        ),
        TopicBlock::entry(
            "invalid Session id",
            "text is trimmed and ASCII-lowercased, then must be a canonical 8-4-4-4-12 hex UUID (format only, version/variant not enforced); invalid refuses with an Error, keeps the text, sends nothing, never falls back to stateless or the stored id",
        ),
        TopicBlock::entry(
            "Ctrl+R",
            "toggle disabled stateless mode from any Chat focus; a valid draft is committed, an empty or invalid draft is dropped and the stored id restored; disabled shows (disabled — no session) dimmed and disabled sends ignore the box; re-enabling resumes the stored id; inert while running or unsaved",
        ),
        TopicBlock::entry(
            "Ctrl+Shift+X",
            "clear chat from any focus (session resets to enabled with a fresh UUID); ignored while running; confirms when a history file exists",
        ),
        TopicBlock::entry(
            "Ctrl+Q/S/N/Z/Y",
            "stay global while typing (also Ctrl+Shift+S)",
        ),
        TopicBlock::entry("Alt+Left/Right", "stay global: input octave"),
        TopicBlock::entry(
            "transcript focus",
            "?, [ and ] keep their shell meanings (help, tab cycle)",
        ),
        TopicBlock::subheading("Chat runs"),
        TopicBlock::entry(
            "one run",
            "one omp run per message; Enter refused while running; header shows elapsed time",
        ),
        TopicBlock::entry(
            "omp",
            "headless per message (omp -p --mode json --approval-mode yolo --append-system-prompt <file>); enabled adds --session-id <uuid> so omp creates then resumes the session, disabled adds --no-session stateless",
        ),
        TopicBlock::entry(
            "BGMRAT_OMP_BIN",
            "omp.exe override for discovery (.cmd/.bat shims refused)",
        ),
        TopicBlock::entry(
            "omp missing",
            "header shows omp not found (naming BGMRAT_OMP_BIN); below 19.4.1 warns to update",
        ),
        TopicBlock::entry(
            "exit 3",
            "omp's cost limit reached: the tab explains the fix",
        ),
        TopicBlock::entry(
            "credentials",
            "login/API-key failures get a hint; stderr tail shown only on failure",
        ),
        TopicBlock::entry(
            "no cap",
            "the app imposes no time/cost cap; Esc stops anytime (song change and quit stop it too)",
        ),
        TopicBlock::subheading("History sidecar"),
        TopicBlock::entry(
            ".bgmrat-chat",
            "plain-JSON history beside the song (version 1); missing means a fresh conversation; optional top-level omp_session_id and session_disabled fields store the session state",
        ),
        TopicBlock::entry(
            "omp_session_id",
            "canonical lowercase UUID of this song's omp session; missing loads a fresh UUID in memory",
        ),
        TopicBlock::entry(
            "session_disabled",
            "boolean disabled flag; missing means enabled; true keeps the stored id but runs stateless with --no-session",
        ),
        TopicBlock::entry(
            "session persistence",
            "opening Chat never creates the sidecar; with no sidecar the toggle stays memory-only until the first history save, and a malformed load shows a fresh enabled UUID whose edits and Ctrl+R toggles stay memory-only with the bytes untouched until Clear chat",
        ),
        TopicBlock::entry(
            "prompt/op/reply",
            "the app appends each prompt, one summary per API mutation during a run, and each reply; app is the only writer",
        ),
        TopicBlock::entry(
            "malformed",
            "reported in the tab; blocks sending until Clear chat resets it (file kept until then); an invalid omp_session_id or a non-boolean session_disabled makes the whole sidecar malformed",
        ),
        TopicBlock::entry(
            "rename",
            "moves the sidecar (with its session id and disabled flag) with the song; open song keeps its conversation",
        ),
        TopicBlock::entry(
            "delete",
            "removes the sidecar; deleting the open song leaves it unsaved and disables Chat",
        ),
        TopicBlock::entry(
            "Save As",
            "onto a brand-new name carries the conversation, session id/disabled state and drafts, moves the sidecar, and does not stop a running agent (the original song reopens fresh); onto an existing file stops the run and binds a fresh enabled empty history (target sidecar reset); onto the bound name is a plain save",
        ),
        TopicBlock::entry(
            "reads/manual",
            "reads, transport start/stop and settings changes, manual edits and undo add no history entries",
        ),
        TopicBlock::subheading("API and skill"),
        TopicBlock::entry(
            "POST /op/<operation>",
            "localhost HTTPS API; omp drives it through the Python CLI (curl is the fallback); JSON envelope ok/result or ok:false/error",
        ),
        TopicBlock::entry(
            "BGMRAT_API_URL",
            "this launch's API base URL (127.0.0.1, ephemeral port)",
        ),
        TopicBlock::entry(
            "BGMRAT_API_TOKEN",
            "bearer token required on every call; rotates each launch",
        ),
        TopicBlock::entry(
            "BGMRAT_API_CACERT",
            "this launch's certificate the CLI trusts (curl fallback: --cacert; -k is loopback only)",
        ),
        TopicBlock::entry(
            "BGMRAT_API_CLI",
            "absolute path of the Python CLI materialized for this run",
        ),
        TopicBlock::entry(
            "python CLI",
            "preferred: python \"$BGMRAT_API_CLI\" song (reads) / op <name> (any operation)",
        ),
        TopicBlock::entry(
            "skill",
            "copy assets/omp-skills/bgmrat-api/SKILL.md to <workspace>/.omp/skills/bgmrat-api/SKILL.md; missing warns and refuses sending",
        ),
        TopicBlock::entry(
            "operations",
            "songs/files, open-song document read, document edits, libraries, generator, playback, settings, templates, export; the per-run generated reference is authoritative",
        ),
        TopicBlock::entry(
            "confirm flags",
            "discard / overwrite / confirm gate destructive calls, else confirmation_needed",
        ),
        TopicBlock::entry(
            "mutations",
            "apply to the live song like manual edits (dirty/undo); the file is written only on save",
        ),
    ],
};
