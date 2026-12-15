//! The complete help keymap: Tracker, Popups, Generator, Dialogs and Mouse
//! coverage across all pages at the whole-shell render seam.

use super::help::{
    DIALOGS_SUBHEADINGS, LIBRARY_SUBHEADINGS, POPUPS_SUBHEADINGS, TOPICS,
    assert_no_page_ends_on_heading, flatten, trimmed, walk_pages,
};
use super::{app, open_help};

/// Every rendered line rejoined with single spaces, across wrapped lines.
fn normalized(lines: &[String]) -> String {
    lines
        .join("\n")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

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
    inside("Popups", &POPUPS_SUBHEADINGS);
    inside("Dialogs", &DIALOGS_SUBHEADINGS);

    // Representative bindings from every topic, plus the Song rename and
    // pattern-info entry points, rejoined across wrapped lines.
    let normalized = normalized(&flat);
    for binding in [
        "Ctrl+S save the song",
        "F2 rename the selected song file",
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
        "Generate song replace the pool and arrangement",
        "starts on Cancel",
        "starts on the last option",
        "Enter commit the trimmed text",
        "wheel over the Songs and Configs tables moves the selection by three",
    ] {
        assert!(
            normalized.contains(binding),
            "rendered keymap contains {binding:?}"
        );
    }
    assert!(headings.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn popups_and_dialogs_continuations_never_orphan_a_heading() {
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
        }),
        "a Popups or Dialogs continuation restates its subheading: {:?}",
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
        "starts on the last option",
        "wheel over the Songs and Configs tables moves the selection by three",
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
