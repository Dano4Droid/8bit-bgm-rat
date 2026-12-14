# Pattern rename modal dialog

Status: ready-for-agent

## Problem Statement

A composer builds a pool of patterns, but the app names them for them: new patterns are
`Pattern N` and every copy appends another `*`. Those names are the only way to tell
patterns apart in the pool and in the arrangement, yet nothing in the app can change
one. A pattern that becomes the bass line stays `Pattern 4`; a copied pattern keeps a
name it outgrew. Library items can be renamed in place with `F2`, so the Song page is
the odd one out, and the composer has to keep a mental map from opaque names to parts.

## Solution

Add a modal text dialog that renames the selected pool pattern. On the Song page, `F2`
opens a bordered "Rename pattern" prompt prefilled with the current name and the caret
at the end. `Enter` confirms, `Esc` cancels; empty or whitespace-only names are refused
inline and the dialog stays open. The new name accepts printable ASCII (including the
`*` suffix the copy action writes) up to 64 characters, duplicates are allowed, and the
rename is one undo step that marks the song dirty. The pool row and every arrangement
slot referencing the pattern show the new name because slots address the pattern by id.

## User Stories

1. As a composer, I want `F2` on the Song page to open a rename prompt for the selected
   pool pattern, so that I can name patterns without a pointer.
2. As a composer, I want the prompt prefilled with the current name and the caret at the
   end, so that a small correction does not require retyping the name.
3. As a composer, I want `Left`/`Right`/`Home`/`End`/`Backspace`/`Delete` to edit the
   prefilled name, so that renaming feels like the app's other name fields.
4. As a composer, I want to type any printable ASCII character, including `*`, so that
   copy-style names and ordinary punctuation stay expressible.
5. As a composer, I want typing capped at 64 characters, so that a stray held key cannot
   exceed the shared 64-character name limit.
6. As a composer, I want `Enter` to confirm the rename, so that the dialog closes and the
   pool row shows the new name.
7. As a composer, I want every arrangement slot that references the pattern to show the
   new name too, so that the arrangement reads consistently.
8. As a composer, I want `Esc` to cancel without changing anything, so that opening the
   dialog by accident is harmless.
9. As a composer, I want an empty or whitespace-only name refused with an inline error
   while the dialog stays open, so that I can correct it instead of losing my edit.
10. As a composer, I want the inline error to clear once I type a valid name, so that the
    dialog does not keep complaining about a fixed input.
11. As a composer, I want confirming the unchanged name to close the dialog without
    touching the undo stack or the dirty flag, so that a no-op rename stays a no-op.
12. As a composer, I want a rename to be one undo step that `Ctrl+Z` restores, so that a
    mistaken name is recoverable like any other edit.
13. As a composer, I want `Ctrl+Y` to reapply the undone rename, so that undo is
    reversible.
14. As a composer, I want a rename to mark the song dirty, so that quitting or opening
    another song prompts me to save.
15. As a composer, I want the rename dialog to capture all input while it is open, so
    that page keys and tab clicks cannot change state behind it.
16. As a composer, I want `F2` to target the pool selection whichever Song pane has
    focus, so that the rename target is predictable and never ambiguous.
17. As a composer, I want `F2` with an empty pattern pool to do nothing, so that there is
    no spurious dialog or error.
18. As a composer, I want duplicate pattern names allowed, so that the app does not
    invent a uniqueness rule the song schema does not have.
19. As a composer, I want renaming to leave arrangement references untouched, so that
    slot order, play range and playback are unchanged by a name edit.
20. As a composer, I want to open the rename dialog while the song transport runs, with
    playback continuing, so that a name fix does not force stopping the music.
21. As a composer, I want a successful rename acknowledged on the status line, so that I
    know the commit happened.
22. As a composer, I want `F2` on the Songs, Configs and Library lists to keep their
    existing meanings, so that the new Song-page binding changes nothing elsewhere.
23. As a composer, I want the `?` help overlay to list the Song-page `F2` binding, so
    that the keymap stays discoverable.
24. As a developer, I want the charset logic in the shared text-field widget, so that
    the dialog composes existing editing behavior instead of reimplementing it.
25. As a developer, I want the rename action to live beside the other Song-page pattern
    operations, so that patterns remain one feature area.

## Implementation Decisions

- **Trigger.** `F2` on the Song page opens the prompt; it always targets the selected
  pool pattern (`selected_pool`), whichever Song pane has focus. This matches the
  user's explicit choice and the `F2`-rename convention on the Songs, Configs and
  Library lists. No prompt is opened when the pool is empty.
- **Dispatch precedence.** The `F2` arm lives in `song::key` beside the `c` (copy) arm,
  so it inherits the shell's existing precedence unchanged: an open dialog, the
  pattern-info popup, the help overlay, or the tracker or generator overlay swallows
  `F2` first, and with no song open the Song page returns early. No new routing is
  added.
- **Dialog.** Add `Dialog::text_pattern_name(title, initial, action)` beside
  `text_name` (`src/ui/dialog.rs:98`), constructing `TextField::pattern_name(initial)`;
  open it from a new `prompt_rename_pattern()` in `src/ui/song/ops.rs` beside
  `copy_pattern` (`:79`), called from the `F2` arm in `song::key` beside the `c` arm
  (`src/ui/song.rs:313`). `TextAction` gains `RenamePattern(PatternId)`; beyond the
  constructor and enum variant, the `dialog.rs` changes are the `commit_text` arm and
  the shared `Edited` error clearing in `handle_dialog_key` below. The `commit_text` arm
  delegates to `rename_pattern(id, value)` in `ops.rs`; that helper owns the
  compare/snapshot/write/`mark_edited` sequence, so the dialog stays a thin prompt. The
  existing text-dialog key handling supplies commit/cancel, and the existing shared
  empty-name guard supplies the `enter a name` inline error; the action must not
  duplicate it. If `rename_pattern` ever finds no song or no such pattern (unreachable
  through input capture), it closes the dialog with `true` and takes no snapshot, so the
  prompt can never strand the user.
- **Charset.** Replace `TextField`'s private `name_charset: bool`
  (`src/ui/widgets/text_field.rs:31`) with a private three-variant `Charset` enum:
  `Free` (today's `new()`: accept all), `Name` (today's `name()`:
  `is_ascii_alphanumeric() || ' ' | '-' | '_'`), and `Pattern`
  (`c.is_ascii_graphic() || c == ' '`, i.e. `0x20..=0x7E`). Add
  `TextField::pattern_name(value)`, mirroring `name()` but with the `Pattern` charset
  and the same `NAME_MAX_CHARS = 64` cap. The two existing predicates and the
  `with_limit` load-whole behavior are unchanged: a loaded initial value is kept whole
  regardless of the cap and typing is refused at 64, so a copied `Pattern 2*` opens
  editable and `*` is accepted.
- **Error clearing.** In `handle_dialog_key`'s `Text` arm (`src/ui/dialog.rs:181-184`),
  an `Edited` outcome clears `error` once `field.trimmed()` is non-empty; `Ignored`
  leaves it. This is a shared change: every text dialog gains it, and an action that
  still fails re-raises its error on the next `Enter` (a stale Save As or rename
  collision error disappears on the next keystroke and returns only if resubmitted).
- **Commit semantics.** The value is trimmed. An empty result is refused by the shared
  guard and the dialog stays open with the error. A result equal to the current name
  closes the dialog with no snapshot and no dirty flag. Otherwise: snapshot once, write
  the name, mark the song edited, and show a transient `Renamed` status (set after
  marking, because marking clears the status).
- **Loaded-name edges.** Loaded names follow the shared field with no special cases
  (validation never constrains `pattern.name`, so hand-edited files can carry anything):
  an over-cap or non-ASCII name loads whole and, confirmed unchanged, closes as a no-op;
  outer whitespace is trimmed on a plain `Enter`, so a padded "unchanged" name is a real
  rename (one snapshot, marked dirty); an empty loaded name cannot be confirmed and can
  only be typed into or cancelled; typing into a name at or over 64 characters is
  refused until deletions bring it below the cap.
- **Undo.** One `push_undo` snapshot per applied rename, so `Ctrl+Z` restores the
  previous name and `Ctrl+Y` reapplies it. Undo stays refused while playback runs, as it
  is for every edit.
- **Invariants.** The rename changes only `pattern.name`: ids, steps, origins, layout,
  arrangement slots, the play range and playback state are untouched. Duplicate names
  are allowed; the schema does not require uniqueness.
- **Playback.** The dialog may be opened and the rename applied while the song plays;
  the transport is not stopped by the dialog or the name edit.
- **Help.** The `?` overlay's Song-page group gains the exact line
  `"  F2               rename the selected pool pattern"`, bumping
  `const LINES: [&str; 20]` in `src/ui/help.rs` to 21. The Lists group's existing
  `F2 rename` line stays as is.
- **Behavior documents.** State the Song page's `F2` rule in the README's Song-page
  bullet list; add `Rename pattern` to the README Dialogs `Text prompts` list
  (`README.md:343`); add it to the main spec's Song `Pattern creation` sentence
  (`.scratch/8bit-bgm-rat/spec.md:481`) and Song keymap summary (`:574`); append the
  printable-ASCII 64-cap charset deviation to the main spec's shared text-field
  paragraph (`:427`); and remove `rename,` from the tracker's `Pattern actions`
  sentence (`:501`), which today claims a tracker rename this spec scopes out.

## Testing Decisions

- A good test drives the shell seam the user drives: `App::handle_key` with synthetic
  key events and, where the dialog is involved, the existing `press`/`press_with`/
  `type_text`/`retype` helpers. Assertions are on observable state: the pattern name
  read from the song, the song dirty flag, the undo stack length and redo behavior, the
  status message, and whether the dialog is open. No new seam is introduced; in-crate
  tests may read `app.dialog` directly.
- The text-field charset is tested at its existing widget seam
  (`src/ui/widgets/text_field.rs`): the pattern-name field accepts `*` and other
  printable ASCII, rejects non-ASCII (`é`, `★`) and control characters (`'\x01'`,
  `'\x7f'` with `NONE` modifiers), and caps typed input at 64 characters. A loaded
  over-cap value stays whole and further typing is refused until deletions drop it below
  the cap (mirroring the existing name-field tests).
- Behavior tests at the shell seam, one per story branch:
  - Stories 6/14/21: `F2`, the field prefilled, `retype` a printable name
    (`Bass* Lead_2`), `Enter` → the name changes, the dialog closes, the song is dirty,
    and the status is `Renamed`.
  - Stories 3/11: `F2` then `Enter` with no edit → the dialog closes, and the name, the
    undo stack length and the dirty flag are unchanged. Assert the undo-length delta
    from before `F2`: setup helpers already push snapshots.
  - Story 8: type junk then `Esc` → name, dirty flag and undo length unchanged, dialog
    closed.
  - Stories 9/10: clear the prefilled value, `Enter` → the dialog stays open, its error
    is `enter a name`, and the name is unchanged; type `x` → the dialog error is gone
    (read `Dialog::Text { error, .. }`); a further `Enter` commits `x`.
  - Stories 12/13: rename, `Ctrl+Z` → the previous name; `Ctrl+Y` → the new name again.
    (Undo is refused while playing, as for every edit.)
  - Story 7: after a rename, the arrangement row rendering shows the new name
    (rendered buffer or `arrangement_rows`), and the slot ids, order and play range are
    unchanged.
  - Stories 16/17: with the arrangement focused, `F2` renames the pool selection while
    a second pool pattern keeps its name; with an empty pool (new song) `F2` opens no
    dialog.
  - Story 19/20: generate, `Space` to play, `F2` + `retype` + `Enter` → the name
    changes, the transport records no `Stop`, and the app is still playing.
  - Trim: `"  Bass  "` commits as `Bass`.
  - Story 23: the help overlay's rendered text contains
    `rename the selected pool pattern`, and the Lists-group `F2 rename` line is still
    present.
- Prior art: the Save As / template-name dialog tests (`type_text`, `retype`), the
  Library name-field tests and the rendered-buffer helpers (`row_text`). The full gate
  remains `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
  `cargo test` from a `vcvars64` shell.

## Out of Scope

- Renaming from the Tracker, the arrangement slot itself (slots are references, not
  named objects), or anywhere but the Song page's `F2`.
- A Rename button on the Song action bars or a mouse route to the dialog.
- Uniqueness checks, duplicate-name disambiguation, or case normalization.
- Changing the copy naming rule (`*` suffix) or renaming library items (they already
  have editable names).
- Bulk rename, name search, or name-based sorting.
- Any change to `F2` on the Songs, Configs and Library lists.

## Further Notes

- Pattern names are display-only for the compiler, transport and export; the generator
  only propagates them (regeneration and rebuild keep a renamed pattern's name), so a
  rename cannot affect audio, playback or song structure — only the saved `name` value.
- Duplicates are already reachable today (copying the same pattern twice yields two
  `X*` patterns), so allowing them in rename keeps one rule instead of two.
- The dialog captures mouse input via the existing dialog gate, so tab clicks and strip
  clicks do nothing while it is open.
- Dialog rendering is inherited: the text prompt draws `> {value}_` inside a border
  clamped to 24..=60 columns, so a name near the 64-character cap clips at the right
  edge. That is the existing text-dialog behavior; this feature neither widens nor
  scrolls it.
