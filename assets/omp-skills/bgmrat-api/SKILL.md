---
name: bgmrat-api
description: Edit the open BGMrat song through the app's localhost HTTPS operation API (never the compressed song files). Use at the start of every BGMrat chat run.
---

# BGMrat API workflow

You are working inside a running BGMrat app. The app owns the live song;
your job is to change it only through the app's localhost HTTPS operation
API. Song files (`.bgmrat`) are gzip-compressed — **never read or edit
them directly**, and never edit the `.bgmrat-chat` history sidecar: the
app is its only writer.

Your primary interface is the Python CLI materialized for this run, not
hand-written `curl`. Four environment variables are set in your process:

- `BGMRAT_API_CLI` — absolute path of the CLI script for this run
- `BGMRAT_API_URL` — base URL, e.g. `https://127.0.0.1:51234`
- `BGMRAT_API_TOKEN` — bearer token, required on every call
- `BGMRAT_API_CACERT` — the launch's certificate (the CLI trusts it)

Discover the CLI from its variable — never reconstruct a temp path:

```sh
python "$BGMRAT_API_CLI" song
```

The addendum also names the current song and embeds the generated
operation reference — the authoritative list of operations, payloads
and responses.

## 1. Read the history first

The per-run addendum names the history sidecar's absolute path
(`….bgmrat-chat` beside the song). Read it before doing anything else:
it holds the user's earlier prompts, one summary per API mutation
already performed, and your earlier replies. A missing file means a
fresh conversation. Build on that context instead of repeating work.

## 2. Read the song with the CLI

Every shaped read calls exactly one operation and prints compact text
built for you — prefer these over the raw `get_song` document:

```sh
python "$BGMRAT_API_CLI" song            # file/dirty, playback, pattern table, arrangement, generator
python "$BGMRAT_API_CLI" patterns        # the pattern table alone (ids, names, spans, layout)
python "$BGMRAT_API_CLI" pattern <id>    # one pattern's step grid across five lanes
python "$BGMRAT_API_CLI" library         # all seven library families
python "$BGMRAT_API_CLI" generator       # generator settings, one key = value per line
python "$BGMRAT_API_CLI" songs           # the song list
python "$BGMRAT_API_CLI" playback        # transport kind and looping flag
python "$BGMRAT_API_CLI" settings        # persisted settings (input octave)
```

- `pattern <id>` accepts `--from A --to B` (0-based, inclusive) to read
  only the columns you care about. An unknown id fails CLI-side as
  `not_found: no pattern <id>` (exit 1).
- Step values print in a fixed display spelling. The display-to-JSON
  mapping is: `.` hold → `null`, `-` rest → `-1`, `<int>` pitch → the
  same integer, `:<lowerhex>` drum key → the same string. The display
  form is for reading only; it is never accepted back verbatim —
  payloads always take the JSON values on the right.
- Any read also accepts `--json`: it prints the full compact
  envelope instead of the text view — except `pattern`, which prints
  the raw pattern object (slices apply only to the text view).

Inspect before you edit: one read that answers the question beats
guessing ids or contents, and reads are free and leave no history.

## 3. Edit with `op`

The generic passthrough calls any operation in the reference — writes
never depend on a curated command:

```sh
python "$BGMRAT_API_CLI" op rename_pattern '{"pattern_id": 1, "name": "Lead"}'
```

- The payload is optional (omitted means `{}`), a positional JSON
  object, or `-` to read the body from stdin (use a heredoc for large
  step payloads). A non-object body is a `bad_payload` error (exit 2).
- On success the CLI prints the operation's `result` as compact JSON
  (ids and summaries included); `--json` prints the full envelope.
- Judge failures by the `code: message` line on stderr and the exit
  code: `3` is `confirmation_needed`, `1` is another API rejection,
  `2` means the call never reached the app (`usage`, `bad_payload`,
  `missing_env`, `unreachable`). Under `--json`, an API failure
  prints its full envelope on stdout instead (exit 1 or 3);
  CLI-level failures are unaffected by `--json` and stay on stderr.
- Destructive calls need the confirm flag named in the reference
  (`discard` / `overwrite` / `confirm`); without it the API returns
  `confirmation_needed` (exit `3`) and changes nothing. Only add the
  flag when the user's request actually asks for that outcome — never
  as a reflex retry.
- Mutations apply immediately to the live song (dirty/undo behave
  exactly like manual edits) but never write the song file to disk
  unless you call the save operation. Save only when asked, or when the
  user clearly expects the change persisted.

## 4. Typical sequence

1. Read the history sidecar named in the addendum.
2. Read the current state first (`song` for the open document —
   pattern ids, arrangement slots, chord spans and steps — plus
   `pattern <id>`, `library`, `generator` or `songs` as needed) to
   find the ids you need.
3. Make each requested change with `op <name> [payload]`, one call per
   change, checking the exit code and result each time.
4. Re-read the affected state (`song` / `pattern <id>`) to verify.
5. Reply briefly: what you changed, and anything the user should check
   by ear or eye. The app automatically records one summary per
   mutation in the history — you do not write summaries yourself.

## Curl fallback (no Python)

The CLI is optional at runtime. Probe for an interpreter first:
`python --version`, then `py -3 --version`, and use the one that
answers with a Python 3.x version (`py -3 "$BGMRAT_API_CLI" …` works
too). Never rely on `python3` alone on Windows — it is a Microsoft
Store stub, not an interpreter. Only when neither probe answers, call
the API directly with `curl` against the same endpoint values:

```sh
curl --cacert "$BGMRAT_API_CACERT" \
  -H "Authorization: Bearer $BGMRAT_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data-binary '{"pattern_id": 1, "name": "Lead"}' \
  "$BGMRAT_API_URL/op/rename_pattern"
```

With curl, always pass `--cacert "$BGMRAT_API_CACERT"` (`-k` is only a
loopback fallback), requests are `POST` only, one per connection, and
you judge success by the JSON envelope (`{"ok": true, "result": {...}}`
or `{"ok": false, "error": {...}}`), not curl's exit code.

## Error recovery

- `confirmation_needed` (CLI exit `3`) — the call needs its confirm
  flag; retry with it only if the request warrants
  discarding/overwriting/deleting.
- `not_found` / `validation_failed` (CLI exit `1`) — re-read state,
  fix the id or payload shape from the reference, and retry once.
- Exit `2` (`unreachable` / `missing_env`) — the call never reached
  the app; stop retrying transports that cannot connect. The token
  comes from `BGMRAT_API_TOKEN` and the cert from `BGMRAT_API_CACERT`;
  never hardcode values from an earlier run, they rotate every launch.
