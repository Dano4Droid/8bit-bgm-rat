# Operation inventory (ticket 02)

Every user-invocable action in `src/ui/`, classified per the spec's shared
operation layer decisions. Classes:

- **DM** — document mutation: applies to the live song, follows the existing
  per-operation undo/dirty semantics, produces a summary.
- **FO** — file operation: workspace file work, atomic writes where the
  existing path is atomic; destructive/dirty-sensitive calls need a flag.
- **AS** — app-state operation: no undo snapshot, no dirty marking, no summary.
- **RO** — read operation: side-effect free, never summarised.
- **UI** — UI-only view state: stays in handlers, not an API operation.

"Migrated" marks the families moved onto `src/ui/operations/` (02 songs
read + pattern rename/delete, 04 song file ops, 05 document edits,
06 libraries/generator, 07 playback/settings/templates/export), per the
spec's per-family cutover. What stays direct is noted per row (library
preview/audition, range copy/paste, internal transport guards).

## Confirm flags (API surface)

| Flag | Operations | UI equivalent today |
|---|---|---|
| `discard` | New song, open song (over a dirty open song); quit over dirty | Dirty dialog (Save/Discard/Cancel) in `document.rs`/`dialog.rs` |
| `overwrite` | Save As onto an existing target; rename song/template onto an existing target; new template onto an existing name; save-template-from-song over the selected template | Save As currently overwrites silently; rename/new-template refuse an existing target inline; save-template-from-song writes over the selected template |
| `confirm` | Delete song, delete template, delete referenced pool pattern, generate song over a non-empty pool | Confirm dialogs (`ConfirmAction` in `dialog.rs`, `request_delete_pattern` in `song/key.rs`, `request_generate_song` in `generator/actions.rs`) |

Missing flag ⇒ structured `confirmation_needed` error (ticket 02 implements
`require_confirmation` and proves all three kinds; `delete_pattern` is the
first production user).

## Shell and global input (`input.rs`, `screen.rs`, `shell.rs`)

| Action | Class | Notes |
|---|---|---|
| Switch tab (`[`/`]`, tab-row click) | UI | Drops library selection and stops preview/audition (handler side effects) |
| Open/close help (`?`, `Esc`), page help (`↑`/`↓`, wheel) | UI | Help pager state only |
| Quit request (`Ctrl+Q`) | AS | `discard` guard via dirty dialog when dirty; no undo/dirty/summary |
| Save (`Ctrl+S`), Save As prompt (`Ctrl+Shift+S`), New request (`Ctrl+N`) | FO | See Songs rows below |
| Undo (`Ctrl+Z`) / Redo (`Ctrl+Y`) | DM | Restores whole-song snapshot, sets dirty, refused while playing; never summarised |
| Input-octave shift (`Alt+←`/`→`, strip octave buttons) | AS | **Migrated: `set_input_octave`** (ticket 07). Settings write; no undo/dirty/summary; refused inside a tracker range selection |
| Strip note click / held audition | AS | Audition channel only; no undo/dirty/summary |
| Mouse-wheel list scrolling, row clicks | UI | Selection/scroll only |

## Songs tab and document files (`songs.rs`, `document.rs`, `dialog.rs`)

| Action | Class | Confirm | Notes |
|---|---|---|---|
| List/rescan songs (`F5`, Refresh, startup) | RO | — | **Migrated: `list_songs`**. Unreadable files list with empty metadata |
| Move song selection (keys, wheel, row click) | UI | — | |
| Open selected song (`Enter`, Open) | FO | `discard` if dirty | **Migrated: `open_song`** (ticket 04). Loads, clears undo/dirty, binds the name; tab switch and session resets stay in the handler. Dirty case prompts first |
| New song (`Ctrl+N`, New) | FO | `discard` if dirty | **Migrated: `new_song`** (ticket 04). Fresh built-in song, dirty=false, undo cleared, binding cleared |
| Save (`Ctrl+S`, Save) | FO | — (own binding) | **Migrated: `save_song`** (ticket 04). Atomic save; asks for a name when untitled. Clears dirty |
| Save As (prompt, text commit) | FO | `overwrite` if target exists | **Migrated: `save_song_as`** (ticket 04). Sets filename, clears dirty. Existing other target raises the UI overwrite confirm |
| Rename song (`F2`, text commit) | FO | `overwrite` if target exists | **Migrated: `rename_song`** (ticket 04). File move; renaming the open song updates its binding, document/dirty untouched. UI refuses an existing target inline |
| Delete song (`Del`, confirm dialog) | FO | `confirm` | **Migrated: `delete_song`** (ticket 04). File delete plus list refresh; deleting the open song clears its binding, document stays open untitled/unsaved |

## Configs / templates tab (`configs.rs`, `document.rs`)

| Action | Class | Confirm | Notes |
|---|---|---|---|
| List/rescan templates (`F5`) | RO | — | **Migrated: `list_templates`** (ticket 07) |
| Move template selection | UI | — | |
| New template (`n`, text commit) | FO | `overwrite` if exists (UI refuses inline) | **Migrated: `create_template`** (ticket 07). Built-in library snapshot |
| Rename template (`F2`, text commit) | FO | `overwrite` if exists (UI refuses inline) | **Migrated: `rename_template`** (ticket 07). File-only |
| Delete template (`Del`, confirm dialog) | FO | `confirm` | **Migrated: `delete_template`** (ticket 07). File-only |
| Save template from song (`s`) | FO | `overwrite` (selected target) | **Migrated: `save_template_from_song`** (ticket 07). Writes open song's library over the selected template |
| Apply template to song (`a`) | DM | — | **Migrated: `apply_template`** (ticket 07). Locked-chord and reference validation first; one undo snapshot, dirty; preview stop stays in the handler/API drain |

## Song page (`song.rs`, `song/ops.rs`, `arrangement.rs`, `range_ops.rs`, `regen_rows.rs`, `info.rs`, `key.rs`)

| Action | Class | Confirm | Notes |
|---|---|---|---|
| Move pool/arrangement selection, switch pane (`Tab`) | UI | — | Leaving pool focus stops song playback (handler side effect) |
| Open tracker (`Enter`, Open) | UI | — | Overlay open; stops song/preview transport (handler side effect) |
| Pattern info popup (`i`, Info) | UI | — | Read-only display; closes on `Esc`/`Enter`/`i` |
| New empty pattern (`n`, New) | DM | — | **Migrated: `new_pattern`**. One undo, dirty; pool selection is handler state |
| Copy pattern (`c`, Copy) | DM | — | **Migrated: `copy_pattern`**. One undo, dirty; selection follows in the handler |
| Rename pattern (`F2`, text commit) | DM | — | **Migrated: `rename_pattern`**. One undo + dirty on change; unchanged name is a no-op (no snapshot/dirty/summary) |
| Delete pool pattern (`Del`, Delete button) | DM | `confirm` if referenced | **Migrated: `delete_pattern`**. One undo + dirty; referenced delete removes its slots; unreferenced needs no flag. Selection repair stays in the handler |
| Insert arrangement reference (`P`, Insert) | DM | — | **Migrated: `insert_arrangement_reference`**. One undo, dirty |
| Replace arrangement reference (`p`, Replace) | DM | — | **Migrated: `replace_arrangement_reference`**. One undo, dirty; same-pattern slot is a true no-op; empty arrangement inserts |
| Duplicate slot as reference (`d` in arrangement) | DM | — | **Migrated: `duplicate_arrangement_slot`**. One undo, dirty; advances arrangement selection (handler) |
| Duplicate slot as new pattern (`Shift+D`) | DM | — | **Migrated: `duplicate_arrangement_slot_as_pattern`**. One undo, dirty |
| Remove arrangement slot (`Del` in arrangement, Remove) | DM | — | **Migrated: `remove_arrangement_slot`**. One undo, dirty; selection clamp stays in the handler (and the API drain) |
| Move pool pattern / arrangement slot (`Ctrl+↑`/`↓`) | DM | — | **Migrated: `move_pattern` / `move_arrangement_slot`**. One undo, dirty; clamped-end move is a no-op |
| Play range set/reset/drag (`Ctrl+←`/`→`, `Ctrl+Shift+⌫`, drag handles) | DM | — | **Migrated: `set_play_range` / `reset_play_range`. Carve-out: marks dirty, takes no undo snapshot.** Changed range stops song playback |
| Cycle song BPM (`t`/`Shift+T`) | DM | — | **Migrated: `cycle_song_bpm`**. One undo, dirty; clears stored preset; stops song playback; status after the dirty mark |
| Toggle bass/drums regen row (`b`/`d` in pool) | DM | — | **Migrated: `toggle_regen_row`**. One undo, dirty; hand-made patterns (no origin) no-op |
| Toggle song looping (`l`) | DM | — | **Migrated: `set_song_looping`** (ticket 07). **Carve-out: marks dirty, no undo snapshot, summary on change** (`playback.looping` is a document field); running song transport picks it up live; same-value set is a no-op |
| Song metadata fields (title/author/notes) | DM | — | **Migrated: `set_song_metadata`** (ticket 05 adds the operation; no UI editor exists). One undo + dirty on change, unchanged is a no-op |
| Song transport toggle (`Space`) | AS | — | Start/stop; no undo/dirty/summary. Start also focuses the pool pane (handler) |

## Tracker overlay (`tracker/mod.rs`, `grid.rs`, `grid/edit.rs`, `range.rs`, `tone.rs`, `params.rs`, `spans.rs`)

| Action | Class | Notes |
|---|---|---|
| Cursor movement (wrap, columns/steps, bar jump), range-anchor toggle, `<<` start-row toggle | UI | Cursor/range/start-row are session view state |
| Note entry, drum entry, rest write, hold write | DM | **Migrated: `set_step_lane_note`**. One undo per changed cell write (snapshots only on change), dirty; audition/cursor advance stay in the grid handler |
| Backspace (clear cell / clear step timing / delete block with anchor) | DM | **Migrated: `clear_step_lane` / `clear_step_timing` / `delete_step_range`**. Snapshot only when something clears (block delete always snapshots, as the handler did); dirty |
| Range copy | UI | Clipboard only (`tracker_clipboard`); status "Copied" |
| Range paste | DM | One undo, dirty; refused without compatible clipboard data. **Stays handler-side**: the clipboard is session UI state with no API surface (ticket 05) |
| Range delete block | DM | **Migrated: `delete_step_range`**. One undo (always, as the handler pushed unconditionally), dirty |
| Range transpose (`Ctrl`+arrows in range) | DM | **Migrated: `transpose_step_range`. Carve-out: dirty only when a pitch actually changes, no undo snapshot**; refused while playing |
| Tone editor (open, cycle tone/wave, name edit, field adjust/digit accumulate, erase) | DM | **Migrated: `update_tone`** (ticket 06). Snapshot once per editor session (`pushed`, handler-owned) via the session apply; dirty on touch; re-audition is AS |
| Step/lane params popup (timing set/clear/adjust/accumulate) | DM | **Migrated: `set_step_timing` / `set_lane_controls` / `set_pattern_layout`** via session applies. Snapshot once per popup session (`ensure_push`, handler-owned), dirty on writes |
| Chord-span editor (focus move, cycle fields, write, delete span) | DM | **Migrated: `set_chord_span` / `delete_chord_span`** via session applies. Snapshot once per editor session, dirty on writes; deleting the step-0 span is refused |
| Tracker transport toggle (`Space`) | AS | One-pattern loop; stop snaps cursor to last played row (handler) |
| Close tracker (`Esc`) | UI | Stops tracker transport (AS side effect) |
| Regenerate / rebuild accompaniment (from grid/generator) | DM | **Migrated: `regenerate_pattern` / `rebuild_pattern`** (ticket 06). One undo, dirty; stale transport stopped |

## Library tab (`library/mod.rs`, `keys.rs`, `edit.rs`, page editors, `reset.rs`, `preview.rs`, `mouse.rs`)

| Action | Class | Notes |
|---|---|---|
| Switch subtab, select item, move row/field focus, clicks | UI | Stops preview, clears tone/instrument selection (handler side effects) |
| Name-row typing for an item | DM | **Migrated: `rename_library_item`** (ticket 06). Snapshot once per edit session (`snapshot_taken`, handler-owned) via the session apply; instrument abbreviation row writes through `update_instrument` |
| Cell/field edits per page (presets, chords/bars/entries/mask, bass, drums, rhythms, tones, instruments) | DM | **Migrated: `update_preset` / `update_tone` / `update_instrument` / `set_bass_cell` / `copy_bass_basic_to_final` / `set_drum_cell` / `set_drum_rows` / `set_rhythm_cell` / `set_chord_bars` / `add_chord_entry` / `delete_chord_entry` / `set_chord_entry_loc` / `toggle_chord_entry_kind` / `set_chord_entry_repeat` / `set_chord_entry_role`** (ticket 06). Snapshot rules per page preserved (session applies for tones/instruments/mask/presets, fresh snapshots for grids/bars/entries); dirty on touch. Chords lock refuses (forbidden) while the pool is non-empty |
| Add item (action button / key) | DM | **Migrated: `add_library_item`**. Snapshot + dirty; preview stopped by handler |
| Copy item | DM | **Migrated: `copy_library_item`**. Snapshot + dirty |
| Delete item | DM | **Migrated: `delete_library_item`**. Reference blockers refuse with an error (no confirm flag); snapshot + dirty when allowed |
| Reorder item (`Ctrl+↑`/`↓` in list) | DM | **Migrated: `move_library_item`**. Snapshot + dirty on change; clamped-end move is a no-op |
| Reset library to built-ins | DM | **Migrated: `reset_library`**. Snapshot + dirty; locked-chord refusal first; no confirm dialog today |
| Apply preset (action) | UI | Stages the preset into the generator form only; the document change happens at Generate-song commit (DM there) |
| Preview toggle / preview playhead | AS | Preview transport; no undo/dirty/summary |
| Audition while editing (notes, tones, instruments) | AS | Audition channel only |

## Generator overlay (`generator/mod.rs`, `actions.rs`, `form/`)

| Action | Class | Confirm | Notes |
|---|---|---|---|
| Open overlay (`g`/`Shift+G`, Generate buttons) | UI | — | Form seeded from the song generator block |
| Move rows, cycle fields, toggle booleans, digit typing, zero row, reroll seed | UI | — | Staged form state only, except transpose commit below |
| Transpose commit with keep-notes | DM | — | **Migrated: `commit_transpose`** (ticket 06). **Carve-out: dirty, no undo snapshot**; out-of-range pitches refused atomically |
| Generate song (action row/`Ctrl+G`) | DM | `confirm` if pool non-empty | **Migrated: `generate_song`**. One undo, dirty; replaces pool/arrangement/generator block; stops replaced transport; closes overlay (handler) |
| Generate pattern (action row/`Ctrl+G`) | DM | — | **Migrated: `generate_pattern`**. One undo, dirty; inserts pattern + arrangement reference; selection fix in handler |
| Regenerate pattern (keep/new seed) / rebuild accompaniment (`Ctrl+R`/`Ctrl+B`) | DM | — | **Migrated: `regenerate_pattern` / `rebuild_pattern`** via `pattern_actions` wrappers. One undo, dirty; stale transport stopped |
| Close overlay (`Esc`) | UI | — | Form discarded |

## Playback, settings, export (`playback.rs`, `audition.rs`, `export.rs`, `app.rs`)

| Action | Class | Notes |
|---|---|---|
| Song transport start/stop, tracker transport start/stop | AS | **Migrated: `start_song_playback` / `start_tracker_playback` / `stop_playback`** (ticket 07); no undo/dirty/summary. Start's pool-pane focus stays in the UI wrapper; transport stop side effects (step view, preview) are the shared `stop_transport` |
| Stop transport on song/pattern replacement, range change, BPM change | AS | Internal guard rails of the DM operations above, not standalone invocables |
| Playback read | RO | **Migrated: `get_playback`** (ticket 07). Transport kind + stored looping flag |
| Settings load at startup | RO | Internal (not invocable); the persisted value is readable via `get_settings` |
| Input-octave shift (persist settings) | AS | **Migrated: `set_input_octave`** (ticket 07); see shell rows |
| Settings read | RO | **Migrated: `get_settings`** (ticket 07). The input octave |
| Export summary (Export page display) | RO | Internal compile-for-display |
| Export `music.json` (`Enter`, Export button) | FO | **Migrated: `export_song`** (ticket 07). Atomic write; **no undo, does not dirty**; summarised as a file/export mutation |

## Internal reads (rendering only, no operation needed)

Status line, transport summary, effective BPM, step view, pool/arrangement
rows, song-info popup body, library page data for drawing, export summary:
all **RO** and side-effect free. They are not user-invocable actions, so
ticket 02 adds no variants for them; an API read of the same facts rides the
migrated read family (`list_songs`/`get_song`) or a later family's reads.

## Ticket 02 migration summary

- Read family migrated: songs list (`list_songs`) — `songs::refresh`
  delegates. A by-name song read has no UI handler to delegate from, so it
  stays with its later slice; `validate_file_name` is delivered now
  (unit-tested) for those file operations to reuse.
- Document-mutation family migrated: pool-pattern rename/delete
  (`rename_pattern`, `delete_pattern`) — `song/ops.rs` handlers delegate;
  pool/arrangement selection repair and status text stay in the handlers.
- Foundation: `OperationClass` (DM/FO/AS/RO; UI-only deliberately has no
  variant), `ConfirmFlags` + `require_confirmation` for all three flags,
  `validate_file_name`/`validate_pattern_name`, structured `OperationError`
  codes (`confirmation_needed`, `not_found`, `validation_failed`, `forbidden`,
  `io_error`), and `OperationOutput::summary` (mutations only).

## Ticket 04 migration summary

- Song file family migrated: new/open/save/save-as/rename/delete
  (`new_song`, `open_song`, `save_song`, `save_song_as`, `rename_song`,
  `delete_song`) — `document.rs` wrappers and the `dialog.rs` Save As /
  rename / delete commits delegate; dirty dialogs, the delete confirm and
  the new Save As overwrite confirm stay the UI confirmation surface.
- Binding semantics moved into the operations: open binds the name, new
  and delete-open clear it (delete-open leaves the document untitled and
  unsaved), Save As sets it, rename-open moves it. Sidecar hooks land in
  ticket 09 at the marked seams in `operations/file_ops.rs`.
- Validation generalized: ticket 02's strict-charset `validate_file_name`
  is now the single safety validator for creation and on-disk names alike
  (separators, traversal, Windows-invalid/reserved names rejected), so
  historically accepted dotted/non-ASCII stems keep working everywhere.
  Binding comparisons are case-insensitive (Windows filesystem), renaming
  onto the bound name is refused, and the API drain refreshes the Songs
  table after API rename/delete like the UI handlers do.

## Ticket 05 migration summary

- Song document-edit family migrated (24 operations):
  `set_song_metadata`, `new_pattern`, `copy_pattern`, `move_pattern`,
  `toggle_regen_row`, `set_pattern_layout`, `set_chord_span`,
  `delete_chord_span` (`operations/doc_ops.rs` + `context_ops.rs`);
  `insert_arrangement_reference`, `replace_arrangement_reference`,
  `duplicate_arrangement_slot`, `duplicate_arrangement_slot_as_pattern`,
  `remove_arrangement_slot`, `move_arrangement_slot`, `set_play_range`,
  `reset_play_range`, `cycle_song_bpm` (`operations/arrangement_ops.rs`);
  `set_step_lane_note`, `clear_step_lane`, `clear_step_timing`,
  `delete_step_range`, `transpose_step_range` (`operations/step_ops.rs`);
  `set_step_timing`, `set_lane_controls` (`operations/timing_ops.rs`).
  Types split to fit the ceilings: `types.rs` (class/confirm/errors),
  `requests.rs`, `outputs.rs`, `summaries.rs`; API payload parsing split
  to `api/parse.rs` + `api/fields.rs`, result encoding to `api/results.rs`.
- Undo/dirty preserved per operation, including the carve-outs: play range
  (dirty always on a non-empty arrangement, no snapshot; reset marks dirty
  even when nothing moves), transpose (no snapshot, dirty only on a real
  pitch change, `forbidden` while playing), block delete (always snapshots,
  as the handler pushed unconditionally), and the tracker session editors
  (params popup and chord-span editor keep one snapshot per session via
  handler-owned `ensure_push` plus operation-layer `*_session` applies that
  never push). Song looping stays direct for ticket 07 (playback family).
- Stays direct, deliberately: the tone editor (edits library tone
  definitions — ticket 06), range copy/paste (the clipboard is session UI
  state with no API surface), regenerate/rebuild (`pattern_actions.rs` —
  ticket 06), and apply-template (`document.rs` — tickets 06/07).
- UI handlers delegate with only view effects left behind: pool/arrangement
  selection follow-ups, status wording, cursor advance/audition, range
  anchor clearing, tracker lane refreshes. The API drain additionally
  clamps the arrangement cursor after a removal, refreshes tracker lanes
  after a layout change on the open pattern, and refreshes the lane-tone
  echo after step edits. `set_song_metadata` is API-only (no UI editor
  exists for the metadata fields).
- Validation parity notes: chord-span writes deliberately keep the manual
  editor's permissive mask rule (root-only masks write fine; only loc range
  and base-fits are refused), drum notes require a mapped instrument, meter
  sets stay bar-start-only with the popup's exact refusal message, and
  pattern/slot/step targets answer `not_found`/`validation_failed`
  structurally. Undo itself stays refused while playing (`App::undo`).

## Ticket 06 migration summary

- Library and generator families migrated (28 operations):
  `get_library`, `get_song_generator` (reads);
  `add_library_item`, `copy_library_item`, `delete_library_item`,
  `move_library_item`, `rename_library_item`, `reset_library`
  (`operations/library_ops.rs` + `library_create.rs`);
  `update_preset`, `update_tone`, `update_instrument`
  (`operations/library_edit_ops.rs`);
  `set_bass_cell`, `copy_bass_basic_to_final`, `set_drum_cell`,
  `set_drum_rows`, `set_rhythm_cell` (`operations/library_cell_ops.rs`);
  `set_chord_bars`, `add_chord_entry`, `delete_chord_entry`,
  `set_chord_entry_loc`, `toggle_chord_entry_kind`,
  `set_chord_entry_repeat`, `set_chord_entry_role`
  (`operations/chord_ops.rs`);
  `generate_song`, `generate_pattern`, `regenerate_pattern`,
  `rebuild_pattern`, `commit_transpose` (`operations/generator_ops.rs`).
  API parsing split to `api/parse_library.rs` + `api/parse_generator.rs`,
  result encoding to `api/results_library.rs`, reference specs to
  `api/reference_library.rs`; the wire gate now consults the chained
  `operation_names()`.
- Undo/dirty preserved per handler, including the carve-outs: transpose
  commits and chord repeat-target writes mark dirty with no snapshot
  (repeat-target summaries only on an actual target change); session
  editors (Library tones/instruments/mask/presets, tracker tone editor,
  name rows) keep handler-owned one-snapshot-per-session applies that
  never push; grid/bars/entry writes snapshot only on change.
  Clamped-end library reorders and same-value bars and chord-loc commits are no-ops
  (no snapshot/dirty) where the old handlers pushed unconditionally.
- Generator parity: operations feed the pure generator the identical
  params/library/chord/seed/timing the overlay handlers fed it;
  operation tests pin generate-song, generate-pattern, regenerate and
  rebuild outputs field-for-field against direct generator calls.
  The transpose commit refuses atomically out of range, exactly like
  the form handler. `generate_song` over a non-empty pool requires
  `confirm` (the overlay's dialog proves the flag in the UI path).
- Stays direct, deliberately: library preview/audition and preset
  Apply staging (UI-only effects), generator form staging (rows,
  cycling, digit typing), playback/settings/templates/export
  (ticket 07), and range copy/paste (ticket 05). The tracker tone
  editor and `pattern_actions` now delegate; `pattern_actions`
  remains as thin status-surfacing wrappers over `execute`.

## Ticket 07 migration summary

- Playback, settings, templates and export families migrated (14
  operations): `start_song_playback`, `start_tracker_playback`,
  `stop_playback`, `get_playback`, `set_song_looping`, `get_settings`,
  `set_input_octave` (`operations/app_state_ops.rs`); `list_templates`,
  `create_template`, `rename_template`, `delete_template`,
  `save_template_from_song`, `apply_template`
  (`operations/template_ops.rs`); `export_song`
  (`operations/export_ops.rs`). API parsing split to
  `api/parse_app.rs`, result encoding to `api/results_app.rs`,
  reference specs to `api/reference_app.rs`.
- Classification preserved: playback start/stop and settings are
  app-state (no undo snapshot, no dirty marking, no summary — the API
  result carries `"summary": null`); the input-octave set keeps its
  tracker-range refusal (`forbidden`) and its historical mutate-first,
  best-effort-persist behaviour. Song looping (left by ticket 05) lands with its
  carve-out: dirty without an undo snapshot, live `set_looped` pickup
  by a running song transport, summary only on an actual change.
  Template file ops need `overwrite` (create/rename/save-from-song onto
  an existing name) and `confirm` (delete) flags; writes use the
  storage layer's atomic save-template path. `apply_template` is a
  document mutation (locked-chord `forbidden`, reference
  `validation_failed`, one snapshot + dirty). Export is the existing
  atomic `export/music.json` write with a summary on success and the
  previous file byte-identical on failure.
- UI handlers delegate with only view effects left behind: song-start
  pool-pane focus, octave-shift silence, Configs-table refresh and
  template dialog inline refusals (the operations' refusal messages
  match the old inline text), preview stop around an apply (handler
  and API drain), and the Export page's status/last-export text. The
  API drain refreshes the Configs table after template file changes.
  Stays direct, deliberately: library preview/audition, internal
  transport stop guards (`stop_playback_if_*` call the shared
  `stop_transport`, not the operation), and range copy/paste.
- This completes the ticket-07 families and with them API coverage of
  every UI mutation family in the inventory; the remaining direct
  items are the deliberate ones noted per row (undo/redo snapshots
  themselves, audition/preview, the quit guard).
