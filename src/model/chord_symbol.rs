//! Shared chord-symbol decoding for one 12-cell mask.
//!
//! The root is the entry's explicit `base` when present, else the mask's
//! derived root (its last `2` cell, or `0`). Chord tones are roles `1`, `2`
//! and `3`; their root-relative intervals are sorted ascending before the
//! quality table is consulted, so masks whose tones wrap past the root keep
//! their quality. Symbols are `<Note><quality>` with sharp-spelled note
//! names: `C`, `Am`, `Dm7`.

use super::chord::{ChordMask, ChordSpan};

/// Note names for the twelve pitch classes, sharp-spelled.
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Decode one mask (with its optional explicit base) to a chord symbol.
pub fn chord_symbol(mask: ChordMask, base: Option<u8>) -> String {
    let root = usize::from(mask.root(base)) % 12;
    let mut intervals: Vec<u8> = mask
        .roles()
        .iter()
        .enumerate()
        .filter(|(_, role)| role.is_chord_tone())
        .map(|(index, _)| ((index + 12 - root) % 12) as u8)
        .collect();
    intervals.sort_unstable();
    let quality = match intervals.as_slice() {
        [0, 4, 7] => "",
        [0, 3, 7] => "m",
        [0, 3, 6] => "dim",
        [0, 4, 8] => "aug",
        [0, 4, 7, 10] => "7",
        [0, 4, 7, 11] => "maj7",
        [0, 3, 7, 10] => "m7",
        [0, 3, 6, 10] => "m7b5",
        [0, 3, 6, 9] => "dim7",
        [0, 2, 7] => "sus2",
        [0, 5, 7] => "sus4",
        _ => "",
    };
    format!("{}{quality}", NOTE_NAMES[root])
}

/// Decode the lowest-loc chord span of a pattern, or `None` without spans.
pub fn lowest_span_chord(spans: &[ChordSpan]) -> Option<String> {
    spans
        .iter()
        .min_by_key(|span| span.loc)
        .map(|span| chord_symbol(span.notes, span.base))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(text: &str) -> ChordMask {
        ChordMask::parse(text).expect("test mask")
    }

    #[test]
    fn decodes_the_derived_root_and_sharp_accidentals() {
        assert_eq!(chord_symbol(mask("209019030909"), None), "C");
        assert_eq!(chord_symbol(mask("109039090209"), None), "Am");
        assert_eq!(chord_symbol(mask("030000200010"), None), "F#");
        assert_eq!(chord_symbol(mask("000200100030"), None), "D#m");
    }

    #[test]
    fn explicit_base_overrides_the_derived_root() {
        // The C-major mask derived from its `2` at cell 0; base 9 makes A
        // the root, so the same chord tones become A's intervals.
        assert_eq!(chord_symbol(mask("209019030909"), Some(9)), "A");
    }

    #[test]
    fn multi_root_masks_take_the_last_root_cell() {
        assert_eq!(chord_symbol(mask("200000020000"), None), "G");
    }

    #[test]
    fn every_required_cell_counts_as_a_chord_tone_for_sevenths() {
        // Dm7: two `1` cells (C and F), a `2` root (D), and a `3` fifth (A).
        assert_eq!(chord_symbol(mask("102001000309"), None), "Dm7");
    }

    #[test]
    fn a_mask_without_a_root_cell_uses_c() {
        assert_eq!(chord_symbol(mask("000000000000"), None), "C");
    }
}
