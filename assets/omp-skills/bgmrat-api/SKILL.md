---
name: bgmrat-api
description: Edit the open BGMrat song through the app's localhost HTTPS operation API (never the compressed song files). Use at the start of every BGMrat chat run.
---

# BGMrat API workflow

You are working inside a running BGMrat app. The app owns the live song;
your job is to change it only through the app's localhost HTTPS operation
API. Song files (`.bgmrat`) are gzip-compressed — **never read or edit
them directly**, and never edit the `.bgmrat-chat` history sidecar: the
app is its only writer. Everything you need is reachable with `curl`
from the `bash` tool.

## 1. Read the history first

The per-run addendum names the history sidecar's absolute path
(`…​.bgmrat-chat` beside the song). Read it before doing anything else:
it holds the user's earlier prompts, one summary per API mutation
already performed, and your earlier replies. A missing file means a
fresh conversation. Build on that context instead of repeating work.

## 2. Call the API with curl

The addendum also names the current song and embeds the generated
operation reference — the authoritative list of operations, payloads
and responses. Three environment variables are set in your process:

- `BGMRAT_API_URL` — base URL, e.g. `https://127.0.0.1:51234`
- `BGMRAT_API_TOKEN` — bearer token, required on every call
- `BGMRAT_API_CACERT` — the launch's certificate, for `curl --cacert`

Example (rename a pattern):

```sh
curl --cacert "$BGMRAT_API_CACERT" \
  -H "Authorization: Bearer $BGMRAT_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data-binary '{"pattern_id": 1, "name": "Lead"}' \
  "$BGMRAT_API_URL/op/rename_pattern"
```

Rules:

- Always pass `--cacert "$BGMRAT_API_CACERT"` ( `-k` is only a loopback
  fallback). Requests are `POST` only, one per connection.
- Judge success by the JSON envelope, not curl's exit code:
  `{"ok": true, "result": {...}}` on success, or
  `{"ok": false, "error": {"code": "...", "message": "..."}}` on
  failure — read the message and adjust.
- Inspect before you edit: the read operations are free and leave no
  history. `get_song` returns the whole open document (patterns with
  ids/names/steps, arrangement, generator, libraries, playback) plus
  its filename and dirty flag; `get_library`, `get_song_generator` and
  `list_songs` read the library, generator settings and song list.
  Prefer one read that answers the question over guessing ids or
  contents.
- Destructive calls need the confirm flag named in the reference
  (`discard` / `overwrite` / `confirm`); without it the API returns a
  structured `confirmation_needed` error and changes nothing. Only add
  the flag when the user's request actually asks for that outcome.
- Mutations apply immediately to the live song (dirty/undo behave
  exactly like manual edits) but never write the song file to disk
  unless you call the save operation. Save only when asked, or when the
  user clearly expects the change persisted.

## 3. Typical sequence

1. Read the history sidecar named in the addendum.
2. Read the current state first (`get_song` for the open document —
   pattern ids, arrangement slots, chord spans and steps live there —
   plus `get_library`, `get_song_generator` or `list_songs` as needed)
   to find the ids you need.
3. Make the requested changes with mutation operations, one call per
   change, checking each envelope.
4. Re-read the affected state to verify the result.
5. Reply briefly: what you changed, and anything the user should check
   by ear or eye. The app automatically records one summary per
   mutation in the history — you do not write summaries yourself.

## Error recovery

- `confirmation_needed` — the call needs its confirm flag; retry with
  it only if the request warrants discarding/overwriting/deleting.
- `not_found` / `validation_failed` — re-read state, fix the id or
  payload shape from the reference, and retry once.
- `401` / TLS trouble — the token comes from `BGMRAT_API_TOKEN` and the
  cert from `BGMRAT_API_CACERT`; never hardcode values from an earlier
  run, they rotate every app launch.
