//! The complete help keymap: Tracker, Popups, Generator, Dialogs and Mouse
//! coverage across all pages at the whole-shell render seam.

use super::help::{
    CHAT_SUBHEADINGS, DIALOGS_SUBHEADINGS, GENERATOR_SUBHEADINGS, LIBRARY_SUBHEADINGS,
    POPUPS_SUBHEADINGS, SFX_SUBHEADINGS, TOPICS, assert_no_page_ends_on_heading, flatten,
    normalized, trimmed, walk_pages,
};
use super::{app, open_help};

#[test]
fn the_complete_keymap_covers_every_topic_subheading_and_representative_binding() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 80, 24);
    let pages = walk_pages(&mut app, 80, 24);
    assert!(pages.len() > 1, "80x24 forces multiple pages");

    let flat = flatten(&pages);
    let text = trimmed(&flat);

    // Every topic heading, in the fixed order.
    let mut previous = 0;
    let mut headings = Vec::new();
    for topic in TOPICS {
        let at = text
            .iter()
            .position(|line| line == topic)
            .unwrap_or_else(|| panic!("topic heading {topic} is rendered"));
        assert!(previous <= at, "topic {topic} keeps its order");
        previous = at;
        headings.push(at);
    }
    let inside = |section: &str, subheadings: &[&str]| {
        let start = text
            .iter()
            .position(|line| line == section)
            .expect("section heading is rendered");
        let next = TOPICS
            .iter()
            .position(|topic| *topic == section)
            .and_then(|index| TOPICS.get(index + 1))
            .map_or(flat.len(), |following| {
                text.iter()
                    .position(|line| line == following)
                    .expect("following topic is rendered")
            });
        let mut at = start;
        for subheading in subheadings {
            let found = text
                .iter()
                .position(|line| line == subheading)
                .unwrap_or_else(|| panic!("{section} subheading {subheading} is rendered"));
            assert!(
                at < found && found < next,
                "{section} subheading {subheading} sits inside its topic"
            );
            at = found;
        }
    };
    inside("Library", &LIBRARY_SUBHEADINGS);
    inside("SFX", &SFX_SUBHEADINGS);
    inside("Chat", &CHAT_SUBHEADINGS);
    inside("Popups", &POPUPS_SUBHEADINGS);
    inside("Generator", &GENERATOR_SUBHEADINGS);
    inside("Dialogs", &DIALOGS_SUBHEADINGS);

    // Representative bindings from every topic, plus the Song rename and
    // pattern-info entry points, rejoined across wrapped lines.
    let normalized = normalized(&flat);
    for binding in [
        "Ctrl+S save the active document",
        "plain Ctrl+S toggles the seed at the pattern's existing seed instead and never saves",
        "F2 rename the selected song or saved SFX file",
        "table songs first, then saved SFX, each group sorted case-insensitively by name",
        "columns name | kind | BPM | bars | patterns | modified",
        "a apply the selected template's library to the open song",
        "F2 rename the selected pool pattern",
        "i pattern info popup",
        "p replace the reference at the arrangement cursor",
        "Tab cycle focus: sub-tabs, list, editor, actions",
        "Enter run the export",
        "o / i transpose the selection up / down",
        "Ctrl+Enter toggle the << play-start row",
        "while playing refused: note, drum and rest writes",
        "Esc/Enter/i close the popup",
        "w write a span at the chosen step",
        "Ctrl+Shift+R regenerate the selected pool pattern keeping its seed",
        "g open the generator for the whole song",
        "Shift+G open the generator for one pattern",
        "Apply a Library preset's Apply opens the generator for the whole song",
        "Generate the pool's Generate button opens the generator for one pattern",
        "target the field rows and actions differ by target",
        "preset a preset also sets song-level values the pattern form does not use",
        "rows preset, seed, bars, share identical, transpose, keep notes, chord progression, tempo, meter, step note, bass, bass quantize, bass final bar, drums, drums final bar, melody tone, sub tone, lowest note, density, use 16ths, default layout; action: Generate song",
        "rows preset, seed, transpose, keep notes, pattern chord, pattern entry, tempo, meter, step note, bass, bass quantize, drums, melody tone, sub tone, lowest note, density, use 16ths, default layout; actions: Generate pattern, Rebuild accompaniment",
        "Ctrl+G run the primary action row (Generate song on the song form, Generate pattern on the pattern form)",
        "Generate song replace the pool and arrangement",
        "Generate pattern generate one bar from the pattern chord and entry",
        "Rebuild Rebuild accompaniment: keep the selected pattern's melody",
        "r / Regenerate open the Regeneration overlay for the selected pool pattern",
        "open on the Song page with the pool focused, r or the Regenerate action button opens the full-screen keyboard-only overlay for the selected pool pattern",
        "Preview candidate dry-run with the current form; renders Preview — seed <seed>",
        "an aligned header line labels the editable value column and the read-only when not overridden column",
        "every override row shows the value regeneration would inherit if left unchanged",
        "Ctrl+R regenerate the current pattern using its retained Regeneration form verbatim",
        "Esc or Close keeps the entered seed, keep seed, overrides and freeze for Ctrl+R without regenerating",
        "Esc keeps those values for Ctrl+R rather than resetting them",
        "Ctrl+Shift+R is ignored in the tracker with no action or status",
        "Ctrl+S toggle the seed at the pattern's existing seed (origin seed when present, otherwise the song generator seed)",
        "plain Ctrl+S is routed here before global save and never saves, opens Save As or dirties the song",
        "Commit regeneration commits through the existing pattern-regeneration operation and keeps the overlay open",
        "starts on Cancel",
        "starts on the last option",
        "Enter commit the trimmed text",
        "wheel over the Files and Configs tables moves the selection by three rows; over help, pages backward / forward one page",
        "Enter send the prompt",
        "Ctrl+Shift+X clear chat from any focus",
        ".bgmrat-chat plain-JSON history beside the song",
        "BGMRAT_API_TOKEN bearer token required on every call",
        "BGMRAT_API_CLI absolute path of the Python CLI materialized for this run",
        "localhost HTTPS API; omp drives it through the Python CLI (curl is the fallback)",
    ] {
        assert!(
            normalized.contains(binding),
            "rendered keymap contains {binding:?}"
        );
    }
    assert!(headings.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(
        !normalized.contains("Ctrl+Shift+R regenerate the pattern keeping its stored seed"),
        "the Tracker topic must not advertise Ctrl+Shift+R"
    );
    assert!(
        !normalized.contains("both Ctrl+R and Ctrl+Shift+R send that seed"),
        "the Regeneration topic must not advertise Tracker Ctrl+Shift+R"
    );
}

#[test]
fn popups_dialogs_and_generator_continuations_never_orphan_a_heading() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 80, 24);
    let pages = walk_pages(&mut app, 80, 24);

    assert_no_page_ends_on_heading(&pages);
    for page in &pages {
        if let Some(topic) = page[0].trim().strip_suffix(" (cont.)") {
            assert!(
                TOPICS.contains(&topic),
                "continuation names a known topic: {topic:?}"
            );
        }
    }
    assert!(
        pages.iter().any(|page| {
            let head = trimmed(&page[..2.min(page.len())]);
            (head[0] == "Popups (cont.)" && POPUPS_SUBHEADINGS.contains(&head[1].as_str()))
                || (head[0] == "Dialogs (cont.)" && DIALOGS_SUBHEADINGS.contains(&head[1].as_str()))
                || (head[0] == "Generator (cont.)"
                    && GENERATOR_SUBHEADINGS.contains(&head[1].as_str()))
        }),
        "a Popups, Dialogs or Generator continuation restates its subheading: {:?}",
        pages
            .iter()
            .map(|page| trimmed(&page[..2.min(page.len())]).join(" | "))
            .collect::<Vec<_>>()
    );
    assert!(
        pages.iter().any(|page| {
            let head = trimmed(&page[..2.min(page.len())]);
            head[0] == "Generator (cont.)" && GENERATOR_SUBHEADINGS.contains(&head[1].as_str())
        }),
        "a Generator continuation restates its subheading: {:?}",
        pages
            .iter()
            .map(|page| trimmed(&page[..2.min(page.len())]).join(" | "))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_new_topics_wrap_at_narrow_widths_without_clipping() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 50, 30);
    let flat = flatten(&walk_pages(&mut app, 50, 30));
    let normalized = normalized(&flat);
    for binding in [
        "o / i transpose the selection up / down",
        "w write a span at the chosen step from the chosen progression entry",
        "Ctrl+Shift+R regenerate the selected pool pattern keeping its seed",
        "Ctrl+S toggle the seed at the pattern's existing seed",
        "starts on the last option",
        "wheel over the Files and Configs tables moves the selection by three rows; over help, pages backward / forward one page",
    ] {
        assert!(
            normalized.contains(binding),
            "narrow render keeps {binding:?} whole"
        );
    }
    assert!(
        flat.iter().any(|line| line.trim() == "Mouse"),
        "the Mouse heading survives wrapping"
    );
}

/// The trimmed lines from one heading up to (excluding) the next heading.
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
fn the_song_topic_lists_the_bpm_shortcut_and_header_bpm() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let flat = flatten(&walk_pages(&mut app, 100, 30));
    let text = trimmed(&flat);
    let song = normalized(section(&text, "Song", "Library"));
    assert!(
        song.contains("t / Shift+T cycle the song-default BPM up / down"),
        "Song topic lists the BPM shortcut: {song}"
    );
    assert!(
        song.contains("header the first line shows BPM <n>"),
        "Song topic lists the header BPM: {song}"
    );
}

#[test]
fn the_tracker_topic_lists_effective_timing_and_step_zero_clearing() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let flat = flatten(&walk_pages(&mut app, 100, 30));
    let text = trimmed(&flat);
    let tracker = normalized(section(&text, "Tracker", "Popups"));
    assert!(
        tracker.contains("tempo <bpm> bpm <meter> 1/<step>"),
        "Tracker topic shows the effective header form: {tracker}"
    );
    assert!(
        tracker.contains("(song <bpm>) appears only when"),
        "Tracker topic shows the song qualifier: {tracker}"
    );
    assert!(
        tracker.contains("per-pattern: each arrangement slot starts from the song defaults"),
        "Tracker topic states the per-slot reset: {tracker}"
    );
    assert!(
        tracker.contains("or the step timing on the control block including step 0"),
        "Tracker topic documents step-0 grid clearing: {tracker}"
    );
}

#[test]
fn the_chat_topic_lists_the_session_id_box_and_no_longer_claims_stateless_only_runs() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let flat = flatten(&walk_pages(&mut app, 100, 30));
    let text = trimmed(&flat);
    let chat = normalized(section(&text, "Chat", "Tracker"));
    for binding in [
        "Tab cycle focus Neutral, Input, Session id, then Transcript, then back to Neutral; Shift+Tab/BackTab reverses",
        "neutral entry focus opening or switching to Chat starts Neutral: ? opens help and bare [ / ] switch tabs, while Enter and printable keys are inert; Tab enters the input",
        "idle in Session id returns to the input",
        "PageUp/PageDown scroll the transcript (from any Chat focus)",
        "click the input row, the Session id box or the transcript focuses that surface",
        "Session id: header box with this song's omp session id",
        "empty Session id sending with an empty box generates a fresh UUID",
        "invalid Session id text is trimmed and ASCII-lowercased",
        "Ctrl+R toggle disabled stateless mode from any Chat focus",
        "(disabled — no session)",
        "one omp run per message",
        "--session-id <uuid> so omp creates then resumes the session",
        "omp_session_id canonical lowercase UUID of this song's omp session",
        "session_disabled boolean disabled flag; missing means enabled",
        "session persistence opening Chat never creates the sidecar",
        "Session id editing draft only until a send or Ctrl+R commits it",
        "Enter ignored (sending needs input focus)",
        "edits inert while disabled, running or unsaved",
        "must be a canonical 8-4-4-4-12 hex UUID (format only, version/variant not enforced)",
        "invalid refuses with an Error, keeps the text, sends nothing, never falls back to stateless or the stored id",
        "a valid draft is committed, an empty or invalid draft is dropped and the stored id restored",
        "disabled sends ignore the box; re-enabling resumes the stored id",
        "with no sidecar the toggle stays memory-only until the first history save",
        "a malformed load shows a fresh enabled UUID whose edits and Ctrl+R toggles stay memory-only with the bytes untouched until Clear chat",
        "an invalid omp_session_id or a non-boolean session_disabled makes the whole sidecar malformed",
    ] {
        assert!(
            chat.contains(binding),
            "Chat topic lists {binding:?}: {chat}"
        );
    }
    for stale in [
        "one stateless omp run per message",
        "no session resume",
        "toggle focus between the input and the transcript",
        "clear chat from either focus",
        "the input row or the transcript focuses",
        "in input focus otherwise move to the transcript",
        "the input is focused by default",
        "Tab toggle focus Input, Session id, then Transcript, then back to Input",
    ] {
        assert!(
            !chat.contains(stale),
            "Chat topic drops stale wording {stale:?}: {chat}"
        );
    }
}

#[test]
fn the_popups_topic_lists_effective_tempo_and_params_step_zero_clearing() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let flat = flatten(&walk_pages(&mut app, 100, 30));
    let text = trimmed(&flat);
    let info = normalized(section(&text, "Pattern info", "Tone editor"));
    assert!(
        info.contains("effective tempo <bpm> bpm <meter> 1/<step>"),
        "Pattern info documents the effective timing line: {info}"
    );
    assert!(
        info.contains("hand-made"),
        "Pattern info covers hand-made patterns: {info}"
    );
    let popups = normalized(section(&text, "Popups", "Generator"));
    let params = normalized(section(&text, "Params", "Chord-span editor"));
    assert!(
        params.contains("step-0 speed, beat and step included"),
        "Params documents step-0 clearing: {params}"
    );
    assert!(
        !popups.contains("cannot be cleared"),
        "no popup still refuses step-0 clearing: {popups}"
    );
}
