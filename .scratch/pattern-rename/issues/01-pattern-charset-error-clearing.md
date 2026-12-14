# 01: Pattern name charset and text-dialog error clearing

**What to build:** The shared single-line text field gains a third character set for pattern names: any printable ASCII including space, capped at the 64-character name limit, with a loaded value kept whole regardless of the cap. Text dialogs gain one shared behavior: an inline error clears on the first edit whose trimmed value is non-empty, while a still-failing commit re-raises it on the next `Enter`. The existing free-text and name fields keep their behavior.

**Blocked by:** None (can start immediately).

**Status:** done

- [x] A pattern-name field accepts printable ASCII (`0x20..=0x7E`), including `*`, punctuation and `_`, and rejects non-ASCII and control characters
- [x] Typing is capped at 64 characters; a loaded value longer than the cap is kept whole and further typing is refused until deletions bring it below the cap
- [x] Free-text and name fields keep their current accepted-character behavior; the existing widget tests pass unchanged
- [x] A text dialog clears its inline error on an `Edited` outcome whose trimmed value is non-empty; `Ignored` keys leave it; a still-failing commit sets it again
- [x] Unit tests cover accept/reject, the typing cap, load-whole, and the dialog error clear
- [x] Quality gate passes
