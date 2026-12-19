//! The `?` help overlay pager: whole-shell render seam.

use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;

use super::{app, open_help, press, walked_help_rows};
use crate::ui::screen::Screen;
use crate::ui::shell::ShellLayout;
use crate::ui::test_support::{draw, row_text};

pub(super) const TOPICS: [&str; 14] = [
    "Global",
    "Songs",
    "Configs",
    "Song",
    "Library",
    "Export",
    "SFX",
    "Chat",
    "Tracker",
    "Popups",
    "Generator",
    "Regeneration",
    "Dialogs",
    "Mouse",
];

pub(super) const SFX_SUBHEADINGS: [&str; 6] = [
    "Keys",
    "Text pane",
    "Grid",
    "Mode and playback",
    "Open picker",
    "Files and status",
];

pub(super) const CHAT_SUBHEADINGS: [&str; 3] = ["Chat runs", "History sidecar", "API and skill"];

pub(super) const POPUPS_SUBHEADINGS: [&str; 4] =
    ["Pattern info", "Tone editor", "Params", "Chord-span editor"];

pub(super) const DIALOGS_SUBHEADINGS: [&str; 3] = ["Dirty prompt", "Confirmations", "Text prompts"];

pub(super) const GENERATOR_SUBHEADINGS: [&str; 2] = ["Song form", "Pattern form"];

pub(super) const LIBRARY_SUBHEADINGS: [&str; 12] = [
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

/// Whether a line is any topic heading or subheading.
fn is_heading(line: &str) -> bool {
    TOPICS.contains(&line)
        || LIBRARY_SUBHEADINGS.contains(&line)
        || SFX_SUBHEADINGS.contains(&line)
        || POPUPS_SUBHEADINGS.contains(&line)
        || DIALOGS_SUBHEADINGS.contains(&line)
        || GENERATOR_SUBHEADINGS.contains(&line)
        || line == "Pool"
        || line == "Arrangement"
}

/// Assert no page ends on a bare heading or subheading.
pub(super) fn assert_no_page_ends_on_heading(pages: &[Vec<String>]) {
    for page in pages {
        let last = trimmed(page)
            .into_iter()
            .rev()
            .find(|line| !line.is_empty())
            .expect("page has content");
        assert!(
            !is_heading(&last),
            "no page ends on a bare heading: {page:?}"
        );
    }
}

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

pub(super) fn walk_pages(app: &mut crate::ui::App, width: u16, height: u16) -> Vec<Vec<String>> {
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

pub(super) fn flatten(pages: &[Vec<String>]) -> Vec<String> {
    pages.iter().flat_map(|page| page.iter().cloned()).collect()
}

/// Every rendered line rejoined with single spaces, across wrapped lines.
pub(super) fn normalized(lines: &[String]) -> String {
    lines
        .join("\n")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn trimmed(lines: &[String]) -> Vec<String> {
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
            let heads: Vec<String> = page
                .iter()
                .map(|line| line.trim())
                .filter(|line| TOPICS.contains(line))
                .map(str::to_owned)
                .collect();
            heads.len() >= 2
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
    assert_no_page_ends_on_heading(&pages);
}

#[test]
fn a_tall_render_holds_every_topic_on_one_page_with_the_plain_title() {
    // Tall enough for the whole keymap on one page at this width.
    let (_directory, mut app, _log) = app();
    let buffer = open_help(&mut app, 100, 1200);
    assert_eq!(app.help_page_count, 1);
    assert_eq!(border_title(&buffer, 100, 1200), "Help — keymap");
    let flat = flatten(&[inner_lines(&buffer, 100, 1200)]);
    let order = topic_heading_order(&flat);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]));

    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Up);
    let buffer = draw(&mut app, 100, 1200);
    assert_eq!(app.help_page, 0);
    assert_eq!(border_title(&buffer, 100, 1200), "Help — keymap");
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

    let buffer = draw(&mut app, 100, 1200);
    assert_eq!(app.help_page_count, 1);
    assert_eq!(app.help_page, 0);
    assert_eq!(border_title(&buffer, 100, 1200), "Help — keymap");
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
    // Every non-empty rendered line of the keymap at width 100. Pin updated
    // when a help entry is added or its wording changes wrap counts.
    assert_eq!(
        one.iter().filter(|line| !line.trim().is_empty()).count(),
        780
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
        normalized(&one).contains(
            "the SFX Open picker and command overlay capture input while the strip stays live"
        ),
        "the last binding stays reachable"
    );
}

#[test]
fn chat_help_describes_the_save_as_carry_and_overwrite_reset() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 100, 7);
    let rows = walked_help_rows(&mut app, 100, 7);
    // Wrapped rows rejoin at word boundaries into the entry sentences.
    let text = rows
        .iter()
        .flat_map(|row| row.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        text.contains("brand-new name carries the conversation"),
        "brand-new Save As carry is described: {text}"
    );
    assert!(
        text.contains("does not stop a running agent"),
        "the carry keeps the run live: {text}"
    );
    assert!(
        text.contains("existing file stops the run"),
        "the overwrite-existing reset is described: {text}"
    );
}

#[test]
fn three_rows_fall_back_to_slices_when_a_heading_chain_cannot_fit() {
    let (_directory, mut app, _log) = app();
    // At inner width 54 the first Global entry wraps to three rows, so the
    // heading chain plus first entry cannot share a three-row page.
    open_help(&mut app, 56, 9);
    let pages = walk_pages(&mut app, 56, 9);
    let flat = flatten(&pages);
    assert!(
        flat.iter().all(|line| !line.contains("(cont.)")),
        "the fallback page is a plain slice: {flat:?}"
    );
    assert_eq!(flat.len().div_ceil(3), pages.len(), "three rows per slice");
    let text = trimmed(&flat);
    assert_eq!(text[0], "Global");
    let joined = normalized(&flat);
    assert!(
        joined.contains(
            "the SFX Open picker and command overlay capture input while the strip stays live"
        ),
        "the whole keymap is reachable through the slices: {joined}"
    );
}
