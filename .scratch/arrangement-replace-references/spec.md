# Arrangement insert vs replace reference

Status: ready-for-agent

## Problem Statement

`p` on the Song page inserts the selected pool pattern as a new arrangement slot at the
cursor, shifting every later slot one position right. There is no way to re-point an
existing slot at a different pattern, so changing one bar of a song means deleting the
slot and re-inserting it — two edits, two undo steps if done separately, and a play range
that moves under the composer. The two operations are also indistinguishable on the
keyboard: `Insert`, `p` and `P` all do the same thing.

## Solution

Split the key by intent. `Shift+P` (and `Insert`, unchanged) inserts a new slot; plain
`p` replaces the reference in the slot at the arrangement cursor. Replace re-points one
`Vec<PatternId>` entry — pattern definitions, other slots, slot count, play range and
transport are all untouched. Both operate on the arrangement cursor whichever Song pane
has focus, neither moves the cursor or steals focus, and neither records a status
message. The arrangement action bar gains a `Replace` button beside `Insert ref`.

## User Stories

1. As a composer, I want `p` to replace the pattern reference in the slot at the cursor,
   so that I can swap one bar without deleting and re-inserting.
2. As a composer, I want `Shift+P` to insert a new slot at the cursor, so that insert and
   replace are distinct actions on neighbouring keys.
3. As a composer, I want `Insert` to keep inserting, so that the existing binding does not
   change.
4. As a composer, I want replace to leave the slot count unchanged, so that the play range,
   the slot indices and the playhead do not move.
5. As a composer, I want replace to leave every pattern definition untouched, so that
   slots already using the old pattern keep their music.
6. As a composer, I want replace on a slot that already holds the selected pool pattern to
   do nothing at all, so that a stray keypress costs me no undo step.
7. As a composer, I want one undo step per applied replace, so that `Ctrl+Z` restores the
   previous reference.
8. As a composer, I want a replace to mark the song dirty, so that quitting prompts me to
   save.
9. As a composer, I want replace on an empty arrangement to insert the reference at slot 0,
   so that the key never feels dead.
10. As a composer, I want `Shift+P` and `p` to work whichever Song pane has focus, so that
    the target is the arrangement cursor and never ambiguous.
11. As a composer, I want neither key to move the arrangement cursor or change pane focus,
    so that repeated edits stay under my hands.
12. As a composer, I want a running transport to keep playing across either edit, so that
    arranging does not require stopping the music.
13. As a composer, I want a `Replace` button on the arrangement action bar, so that the
    mouse can do what `p` does.
14. As a composer, I want the `?` help overlay to list both bindings, so that the keymap
    stays discoverable.

## Implementation Decisions

- **Operations.** Two App methods beside the existing insert: one that inserts a new
  reference at the arrangement cursor (today's `insert_arrangement_reference`, behavior
  unchanged), and a new `replace_arrangement_reference` that writes the selected pool
  pattern id into `arrangement[arrangement_selection]`. Replace changes exactly one entry;
  it never touches `pattern.name`, steps, origins, the slot count, the play range or
  `playback.looping`.
- **No-op replace.** When the target slot already holds the selected id, return before
  `push_undo`, `mark_edited` and any write: no snapshot, no dirty flag, no status.
- **Empty arrangement.** Replace with zero slots falls back to the insert path, placing the
  reference at slot 0 and setting the range `0/0` exactly as insert does. A cursor past the
  end clamps to the last slot; it cannot otherwise drift there because the renderer clamps
  the selection.
- **Keys.** In the Song-page key handler, `KeyCode::Char('P')` with no `CONTROL`/`ALT`
  inserts and `KeyCode::Char('p')` replaces; accept the uppercase character with or without
  `SHIFT` in the modifiers, because terminals differ on whether a shifted letter reports
  `SHIFT` (the tracker's `Shift`+`S` range toggle takes the same approach). `Insert` keeps
  inserting. The focus guard is the same as insert's: both act on the arrangement cursor
  regardless of `song_focus`.
- **State around the edit.** Neither key moves `arrangement_selection`, changes
  `song_focus`, or stops playback. Replace pushes one snapshot and marks the song dirty.
  Neither sets a transient status message.
- **Mouse.** `SongPatternCommand` gains `Replace`, rendered as the `Replace` button between
  `Insert ref` and `Duplicate` on the arrangement action bar and dispatched like the other
  pattern commands. Five labels stay well inside the minimum content width.
- **Help and docs.** The `?` overlay's Song-page group states both keys; the main spec's
  Song `Arrangement editing` sentence, the Song keymap summary and the README Song bullets
  name `p` as replace and `Shift+P`/`Insert` as insert.

## Testing Decisions

- A good test drives the shell seam (`App::handle_key` with synthetic keys via the existing
  `press`/`press_with` helpers) and asserts on the arrangement vector, the pattern
  definitions, `arrangement_selection`, `song_focus`, the dirty flag, the undo stack length
  and the recorded audio calls. No new seam.
- Replace tests: re-points only the cursor slot and leaves slot count, play range, cursor,
  focus and every pattern definition unchanged; two slots sharing the old pattern still
  compile that pattern; one undo step and `Ctrl+Z` restores the old id; a real replace is
  dirty.
- No-op test: replacing the slot with the id it already holds changes nothing — undo length,
  dirty flag and the arrangement are all unchanged.
- Empty test: replace on an empty arrangement yields `vec![id]` with range `0/0`.
- Insert tests: `Shift+P` and `Insert` both grow the arrangement and keep today's
  range-growth rule; `p` never grows the arrangement except on the empty fallback.
- Playback test: play, `p` replace, assert the app is still playing and no `Call::Stop` was
  recorded.
- Mouse test: clicking the `Replace` button re-points the cursor slot.
- Help test: the rendered overlay lists both bindings.
- Prior art: `p_inserts_the_pool_pattern_into_the_arrangement`,
  `duplicating_the_last_slot_extends_a_whole_range_so_it_plays` and the other
  `src/ui/app/tests/song.rs` arrangement tests. The full gate remains `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings` and `cargo test` from a `vcvars64` shell.

## Out of Scope

- Writing a pattern's steps into the definition a slot references (a destructive
  "replace definition", affecting every slot that shares it).
- Swapping two slots, drag-and-drop reordering with the mouse, multi-slot replace, or
  replacing across a play-range selection.
- Any change to `c` (copy to a new pattern), `d` (duplicate slot), `Delete` or the pool
  action bar.
- A confirmation prompt or a status message for either key.

## Further Notes

- A slot is a reference; "overwrite" would name a data-destroying edit that this is not.
  The UI says **Replace**, never "overwrite".
- `p` means "preview" on the Library pages and on the Bass/Drums/Rhythms grids; that is a
  different screen and is unchanged.
- Replace is O(1): one index write. It does not re-sort, re-index or recompile.
