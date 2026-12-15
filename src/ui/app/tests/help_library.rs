//! The Library and Export help topics: content coverage and layout at the
//! whole-shell render seam.

use super::help::{
    LIBRARY_SUBHEADINGS, assert_no_page_ends_on_heading, flatten, trimmed, walk_pages,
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
    let normalized = normalized(&flat);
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
    assert_no_page_ends_on_heading(&pages);
}

#[test]
fn library_entries_wrap_and_stack_at_narrow_widths_without_clipping() {
    let (_directory, mut app, _log) = app();
    open_help(&mut app, 50, 30);
    let flat = flatten(&walk_pages(&mut app, 50, 30));
    let normalized = normalized(&flat);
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
