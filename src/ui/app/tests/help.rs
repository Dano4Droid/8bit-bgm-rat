//! The `?` help overlay pager: whole-shell render seam.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::{app, open_help, press};
use crate::ui::screen::Screen;
use crate::ui::shell::ShellLayout;
use crate::ui::test_support::{draw, row_text};

const TOPICS: [&str; 6] = ["Global", "Songs", "Configs", "Song", "Library", "Export"];

const LIBRARY_SUBHEADINGS: [&str; 12] = [
    "Focus",
    "Sub-tabs",
    "Lists",
    "Editor",
    "Actions",
    "Presets",
    "Chords",
    "Bass",
    "Drums",
    "Rhythms",
    "Tones",
    "Instruments",
];

/// Every heading or subheading a page must never end on.
const ALL_HEADINGS: [&str; 20] = [
    "Global",
    "Songs",
    "Configs",
    "Song",
    "Library",
    "Export",
    "Pool",
    "Arrangement",
    "Focus",
    "Sub-tabs",
    "Lists",
    "Editor",
    "Actions",
    "Presets",
    "Chords",
    "Bass",
    "Drums",
    "Rhythms",
    "Tones",
    "Instruments",
];

fn content_rect(width: u16, height: u16) -> Rect {
    ShellLayout::new(Rect::new(0, 0, width, height)).content
}

fn inner_lines(buffer: &ratatui::buffer::Buffer, width: u16, height: u16) -> Vec<String> {
    let content = content_rect(width, height);
    if content.width < 2 || content.height < 2 {
        return Vec::new();
    }
    (content.y + 1..content.bottom() - 1)
        .map(|y| {
            row_text(buffer, y)
                .chars()
                .skip(1)
                .take(usize::from(content.width - 2))
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn border_title(buffer: &ratatui::buffer::Buffer, width: u16, height: u16) -> String {
    let y = content_rect(width, height).y;
    row_text(buffer, y)
        .chars()
        .skip(1)
        .take_while(|c| *c != '┐')
        .collect::<String>()
        .trim_start()
        .trim_end_matches(['─', ' '])
        .to_owned()
}

fn walk_pages(app: &mut crate::ui::App, width: u16, height: u16) -> Vec<Vec<String>> {
    let mut pages = vec![inner_lines(&draw(app, width, height), width, height)];
    while app.help_page + 1 < app.help_page_count {
        press(app, KeyCode::Down);
        pages.push(inner_lines(&draw(app, width, height), width, height));
    }
    assert_eq!(
        app.help_page + 1,
        app.help_page_count,
        "walking Down lands on the last page"
    );
    pages
}

fn flatten(pages: &[Vec<String>]) -> Vec<String> {
    pages.iter().flat_map(|page| page.iter().cloned()).collect()
}

fn trimmed(lines: &[String]) -> Vec<String> {
    lines.iter().map(|line| line.trim().to_owned()).collect()
}

/// First index of each natural topic heading, in order.
fn topic_heading_order(lines: &[String]) -> Vec<usize> {
    let text = trimmed(lines);
    let mut indices = Vec::new();
    for topic in TOPICS {
        indices.push(
            text.iter()
                .position(|line| line == topic)
                .unwrap_or_else(|| panic!("topic heading {topic} is rendered")),
        );
    }
    indices
}

#[test]
fn the_first_page_shows_global_with_a_page_indicator_and_the_live_strip() {
    let (_directory, mut app, _log) = app();
    let buffer = open_help(&mut app, 100, 30);

    assert_eq!(app.current_screen(), Screen::Help);
    assert_eq!(app.help_page, 0);
    assert!(app.help_page_count > 1, "100x30 cannot hold every topic");
    assert_eq!(
        border_title(&buffer, 100, 30),
        format!("Help — keymap (1/{}) · ↑/↓ pages", app.help_page_count)
    );
    let lines = inner_lines(&buffer, 100, 30);
    assert_eq!(lines[0].trim(), "Global");
    assert!(row_text(&buffer, 26).contains('▄'), "strip stays visible");
    assert!(
        row_text(&buffer, 29).contains("octave"),
        "hints stay visible"
    );
}

#[test]
fn paging_down_reaches_every_topic_in_order_and_up_returns_to_global() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let pages = walk_pages(&mut app, 100, 30);
    assert_eq!(pages.len(), app.help_page_count);

    let flat = flatten(&pages);
    let order = topic_heading_order(&flat);
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "topic headings in order at {order:?}"
    );
    for page in &pages {
        let first = page[0].trim();
        assert!(
            !first.starts_with("(cont.)") && !first.starts_with('('),
            "no bare continuation marker: {first:?}"
        );
        if let Some(topic) = first.strip_suffix(" (cont.)") {
            assert!(TOPICS.contains(&topic), "continuation names its topic");
        }
    }

    // Clamped at the last page, then Up walks back to Global.
    press(&mut app, KeyCode::Down);
    draw(&mut app, 100, 30);
    assert_eq!(app.help_page, app.help_page_count - 1);
    for _ in 0..app.help_page_count {
        press(&mut app, KeyCode::Up);
    }
    let buffer = draw(&mut app, 100, 30);
    assert_eq!(app.help_page, 0);
    assert_eq!(inner_lines(&buffer, 100, 30)[0].trim(), "Global");
}

#[test]
fn topics_flow_continuously_and_continuation_pages_repeat_the_topic_title() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 30);
    let pages = walk_pages(&mut app, 100, 30);

    assert!(
        pages.iter().any(|page| {
            page.iter()
                .any(|line| line.contains("refresh the template list"))
                && page.iter().any(|line| line.trim() == "Song")
        }),
        "a page carries two topics: {:?}",
        pages
            .iter()
            .map(|page| trimmed(page).join(" | "))
            .collect::<Vec<_>>()
    );

    let (_directory, mut app, _log) = super::app();
    open_help(&mut app, 80, 26);
    let pages = walk_pages(&mut app, 80, 26);
    assert!(
        pages.iter().skip(1).any(|page| {
            page[0].trim().ends_with(" (cont.)")
                && TOPICS.contains(&page[0].trim().strip_suffix(" (cont.)").unwrap_or_default())
        }),
        "a continuation page repeats its topic: {:?}",
        pages.iter().map(|page| page[0].clone()).collect::<Vec<_>>()
    );
    for page in &pages {
        let last = trimmed(page)
            .into_iter()
            .rev()
            .find(|line| !line.is_empty())
            .expect("page has content");
        assert!(
            !ALL_HEADINGS.contains(&last.as_str()),
            "no page ends on a bare heading: {page:?}"
        );
    }
}

#[test]
fn a_tall_render_holds_every_topic_on_one_page_with_the_plain_title() {
    let (_directory, mut app, _log) = app();
    let buffer = open_help(&mut app, 100, 230);
    assert_eq!(app.help_page_count, 1);
    assert_eq!(border_title(&buffer, 100, 230), "Help — keymap");
    let flat = flatten(&[inner_lines(&buffer, 100, 230)]);
    let order = topic_heading_order(&flat);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]));

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Up);
    let buffer = draw(&mut app, 100, 230);
    assert_eq!(app.help_page, 0);
    assert_eq!(border_title(&buffer, 100, 230), "Help — keymap");
}

#[test]
fn long_actions_wrap_on_word_boundaries_aligned_to_the_action_column() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 50, 30);
    let flat = flatten(&walk_pages(&mut app, 50, 30));
    let at = flat
        .iter()
        .position(|line| line.contains("replace the reference at"))
        .expect("the Song p entry wraps here");
    // Two-space indent, the longest key label (20) and a two-space gap.
    assert_eq!(
        flat[at + 1],
        format!("{}the arrangement cursor", " ".repeat(24))
    );
    assert!(
        !flat
            .iter()
            .any(|line| line.contains("replace the reference at the arrangement cursor")),
        "the long action is not clipped onto one line"
    );
}

#[test]
fn a_word_longer_than_the_action_column_hard_breaks() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 30, 30);
    let flat = trimmed(&flatten(&walk_pages(&mut app, 30, 30)));
    let at = flat
        .iter()
        .position(|line| line == "arra")
        .expect("arrangement hard-breaks at the 4-cell action column");
    assert_eq!(flat[at + 1], "ngem");
}

#[test]
fn widths_too_narrow_for_the_key_column_stack_key_above_action() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 20, 30);
    let flat = flatten(&walk_pages(&mut app, 20, 30));

    let p_at = flat
        .iter()
        .position(|line| line.trim() == "p")
        .expect("the stacked Song p key stands alone");
    assert!(
        flat[p_at + 1].starts_with("  replace"),
        "the action is indented under its key: {:?}",
        flat[p_at + 1]
    );
    for key in ["F2", "Shift+P"] {
        assert!(
            flat.iter().any(|line| line.trim() == key),
            "stacked key {key} stands alone"
        );
    }
}

#[test]
fn an_entry_taller_than_a_page_splits_and_repeats_its_key_with_cont() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 27, 18);
    let pages = walk_pages(&mut app, 27, 18);
    let flat = trimmed(&flatten(&pages));
    assert!(
        flat.iter().any(|line| line.starts_with("p (cont.)")),
        "the tall p entry repeats its key: {flat:?}"
    );
    assert!(
        flat.iter().any(|line| line == "Song (cont.)"),
        "its continuation page restates the topic: {flat:?}"
    );
    assert!(
        flat.iter().any(|line| line == "Song"),
        "the topic still starts"
    );
    assert!(
        pages.iter().any(|page| {
            let head = trimmed(&page[..3.min(page.len())]);
            head == ["Song (cont.)", "Arrangement", "p (cont.)"]
        }),
        "the split falls inside the Arrangement subheading: {:?}",
        pages
            .iter()
            .map(|page| trimmed(&page[..3.min(page.len())]).join(" | "))
            .collect::<Vec<_>>()
    );
}

#[test]
fn resizing_while_open_repaginates_and_clamps_the_page() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 60, 18);
    let small_count = app.help_page_count;
    assert!(small_count > 2, "the small size paginates: {small_count}");
    for _ in 0..small_count {
        press(&mut app, KeyCode::Down);
    }
    draw(&mut app, 60, 18);
    assert_eq!(app.help_page, small_count - 1);

    let buffer = draw(&mut app, 100, 30);
    assert!(app.help_page_count < small_count, "growing reduces pages");
    assert_eq!(
        app.help_page,
        app.help_page_count - 1,
        "clamped to the new last page"
    );
    assert_eq!(
        border_title(&buffer, 100, 30),
        format!(
            "Help — keymap ({}/{}) · ↑/↓ pages",
            app.help_page_count, app.help_page_count
        )
    );

    let buffer = draw(&mut app, 100, 230);
    assert_eq!(app.help_page_count, 1);
    assert_eq!(app.help_page, 0);
    assert_eq!(border_title(&buffer, 100, 230), "Help — keymap");
}

#[test]
fn zero_inner_body_renders_no_body_as_one_inert_page() {
    let (_directory, mut app, _log) = app();
    let buffer = open_help(&mut app, 100, 6);
    assert_eq!(inner_lines(&buffer, 100, 6), Vec::<String>::new());
    assert_eq!(app.help_page_count, 1);
    press(&mut app, KeyCode::Down);
    draw(&mut app, 100, 6);
    assert_eq!(app.help_page, 0);

    let (_directory, mut app, _log) = super::app();
    open_help(&mut app, 2, 30);
    assert_eq!(
        app.help_page_count, 1,
        "zero inner columns are one inert page"
    );

    // At an inner width of two the stacked indent drops away so entry text
    // stays reachable instead of clipping behind it.
    let (_directory, mut app, _log) = super::app();
    open_help(&mut app, 4, 30);
    let flat = trimmed(&flatten(&walk_pages(&mut app, 4, 30)));
    assert!(
        flat.iter().any(|line| line == "pr"),
        "entry text stays reachable at inner width 2: {flat:?}"
    );
}

#[test]
fn one_and_two_row_bodies_are_plain_slices_of_every_line_in_order() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 7);
    let one = flatten(&walk_pages(&mut app, 100, 7));
    assert!(
        one.iter().all(|line| !line.contains("(cont.)")),
        "slice pages carry no continuation headings"
    );
    assert_eq!(
        one.iter().filter(|line| !line.trim().is_empty()).count(),
        179
    );

    let (_directory, mut app, _log) = super::app();
    open_help(&mut app, 100, 8);
    let two = flatten(&walk_pages(&mut app, 100, 8));
    let mut two_text = trimmed(&two);
    while two_text.last().is_some_and(|line| line.is_empty()) {
        two_text.pop();
    }
    assert_eq!(trimmed(&one), two_text, "both slice the same stream");
    assert_eq!(trimmed(&one)[0], "Global");
    assert!(
        trimmed(&one)
            .last()
            .is_some_and(|line| line.contains("previous file kept")),
        "the last binding stays reachable"
    );
}

#[test]
fn three_rows_fall_back_to_slices_when_a_heading_chain_cannot_fit() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 34, 9);
    let pages = walk_pages(&mut app, 34, 9);
    let flat = flatten(&pages);
    assert!(
        flat.iter().all(|line| !line.contains("(cont.)")),
        "the fallback page is a plain slice: {flat:?}"
    );
    assert_eq!(flat.len().div_ceil(3), pages.len(), "three rows per slice");
    let text = trimmed(&flat);
    assert_eq!(text[0], "Global");
    assert!(
        text.iter().any(|line| line == "arrangem"),
        "hard break survives: {text:?}"
    );
    assert_eq!(
        text.iter()
            .rev()
            .find(|line| !line.is_empty())
            .expect("last line"),
        "kept"
    );
}

#[test]
fn library_and_export_topics_cover_every_subheading_and_representative_binding() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 80, 24);
    let pages = walk_pages(&mut app, 80, 24);
    assert!(pages.len() > 1, "80x24 forces multiple pages");

    let flat = flatten(&pages);
    let text = trimmed(&flat);
    // Library sits between Song and Export, with every subheading in order.
    let library_at = text
        .iter()
        .position(|line| line == "Library")
        .expect("Library heading is rendered");
    let export_at = text
        .iter()
        .position(|line| line == "Export")
        .expect("Export heading is rendered");
    assert!(library_at < export_at, "Library precedes Export");
    let mut previous = library_at;
    for subheading in LIBRARY_SUBHEADINGS {
        let at = text
            .iter()
            .position(|line| line == subheading)
            .unwrap_or_else(|| panic!("Library subheading {subheading} is rendered"));
        assert!(
            previous < at && at < export_at,
            "subheading {subheading} sits inside Library at {at}"
        );
        previous = at;
    }

    // Representative bindings, rejoined across wrapped lines.
    let joined = flat.join("\n");
    let normalized = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    for binding in [
        "Tab cycle focus: sub-tabs, list, editor, actions",
        "Space cycle a note role",
        "1-F write that instrument key and advance",
        "p preview the focused row",
        "Enter/Space run the selected button",
        "Enter run the export",
        "Export music.json button runs the export",
    ] {
        assert!(
            normalized.contains(binding),
            "rendered keymap contains {binding:?}"
        );
    }
    for refusal in [
        "no song refused: open a song to export",
        "empty arrangement refused: arrangement has no slots",
        "empty pool refused: pool has no patterns",
        "compile failure refused: the song does not compile",
    ] {
        assert!(
            normalized.contains(refusal),
            "rendered keymap contains refusal {refusal:?}"
        );
    }
    assert!(
        normalized.contains("export/music.json the output path"),
        "the export output path is documented"
    );
}

#[test]
fn library_continuation_pages_repeat_the_title_and_active_subheading() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 80, 24);
    let pages = walk_pages(&mut app, 80, 24);

    assert!(
        pages.iter().any(|page| {
            let head = trimmed(&page[..3.min(page.len())]);
            head.len() == 3
                && head[0] == "Library (cont.)"
                && LIBRARY_SUBHEADINGS.contains(&head[1].as_str())
                && !head[2].is_empty()
        }),
        "a continuation page restates Library and its subheading: {:?}",
        pages
            .iter()
            .map(|page| trimmed(&page[..2.min(page.len())]).join(" | "))
            .collect::<Vec<_>>()
    );
    for page in &pages {
        let last = trimmed(page)
            .into_iter()
            .rev()
            .find(|line| !line.is_empty())
            .expect("page has content");
        assert!(
            !ALL_HEADINGS.contains(&last.as_str()),
            "no page ends on a bare heading: {page:?}"
        );
    }
}

#[test]
fn library_entries_wrap_and_stack_at_narrow_widths_without_clipping() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 50, 30);
    let flat = flatten(&walk_pages(&mut app, 50, 30));
    let joined = flat.join("\n");
    let normalized = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        normalized.contains("Ctrl+C copy basic over final"),
        "the Library copy entry wraps whole at 50 wide"
    );
    assert!(
        flat.iter().any(|line| line.trim() == "Library"),
        "the Library heading survives wrapping"
    );

    let (_directory, mut app, _log) = super::app();
    open_help(&mut app, 20, 30);
    let flat = flatten(&walk_pages(&mut app, 20, 30));
    let ctrl_c = flat
        .iter()
        .position(|line| line.trim() == "Ctrl+C")
        .expect("the stacked Ctrl+C key stands alone");
    assert!(
        flat[ctrl_c + 1].starts_with("  copy basic"),
        "the stacked action sits under its key: {:?}",
        flat[ctrl_c + 1]
    );
}
