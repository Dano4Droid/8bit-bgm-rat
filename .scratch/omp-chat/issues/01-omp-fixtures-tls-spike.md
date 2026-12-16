# 01: Spike — omp 19.7.0 event fixtures and TLS verification

**What to build:** A research spike that captures real headless omp output and proves the loopback HTTPS transport assumptions before implementation. Capture raw NDJSON from an `omp -p --mode json --no-session --approval-mode yolo` run that makes at least one tool/API call and finishes; save the samples as reusable test fixtures covering text/thinking deltas, tool execution, assistant `message_end` with usage, and terminal `agent_end` (including nonterminal frames if observed). Stand up a minimal self-signed HTTPS listener and verify Windows `curl.exe` reaches it with `--cacert <cert>`, confirms the `-k` fallback, and observes `Authorization: Bearer` header behaviour. Record findings in the ticket file. No production code.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Saved NDJSON fixtures from a real omp 19.7.0 tool-using headless run cover text and thinking deltas, tool start/end, assistant `message_end` with usage, and terminal `agent_end`.
- [x] Findings record exact event field shapes, whether `--output-schema` is needed, and how nonterminal `agent_end` frames appear.
- [x] A temporary self-signed loopback HTTPS listener is reached successfully by the machine's `curl.exe` using `--cacert`, and the `-k` fallback and bearer-header behaviour are recorded.
- [x] No production application files are changed.

## Findings

All claims below were observed on this machine on 2026-12-16. Temporary capture, certificate, and listener files were deleted after recording; only the fixtures and this ticket remain.

### omp capture (fixtures)

- Binary/version: `C:\Users\dana_\AppData\Local\omp\omp.exe`, `omp --version` → `omp/19.7.0`. (`omp --help` confirmed `-p/--print`, `--mode=<text|json|rpc|acp|rpc-ui>`, `--no-session`, `--approval-mode=<always-ask|always-ask-cached|write|yolo>`, `--append-system-prompt`, `--output-schema`.)
- Fixture run (saved, trimmed): cwd = a temp workspace containing one `input.txt`; command `omp -p --mode json --no-session --approval-mode yolo "Use the bash tool to list the files in the current directory and run pwd. Then report the listing briefly and say done."` → exit `0`, stderr empty, 84 raw NDJSON lines / 63,006 bytes.
- Saved fixture: `tests/fixtures/omp-chat/run-tool-ndjson.jsonl` (77 lines / 26,420 bytes) plus `tests/fixtures/omp-chat/expected-events.json` derived expectations. Every fixture line is a verbatim raw line in raw order (verified as a subsequence); only whole lines were pruned: 4 repeated `tool_execution_update` frames with growing `details.trace` (raw lines 24–27) and the `toolResult` `message_start`/`message_end` pair + first `turn_end` (raw lines 29–31), whose content duplicates kept frames. No field was synthesized or edited. (The pruned `toolResult` message shape is described under `message_start`/`message_end` below and remains visible inside `agent_end.messages` in the fixture.)
- Default model (no `--model`/`--thinking` passed): `provider: "commandcode"`, `model: "deepseek/deepseek-v4.1-flash"`, `api: "openai-responses"`. Thinking deltas are emitted in `--mode json` without `--print-thoughts`.

### Exact event field shapes (fixture run)

- `session`: `{type, version: 3, id, timestamp (ISO-8601), cwd}` — first frame, once. Spec: ignored (no resume).
- `agent_start`, `turn_start`: `{type}` only.
- `message_start` / `message_end`: `{type, message}`. `message.role` discriminates:
  - `user`: `{role, content: [{type: "text", text}], attribution: "user", timestamp (epoch ms)}`; no usage.
  - `assistant` at `message_start`: `{role, content, api, provider, model, usage (all-zero object), stopReason: "stop", timestamp, responseId, credentialId}`, where `content` may already hold a partial seeded block rather than always being empty (observed: a `toolCall` block with `arguments: {}` on the tool turn; a partial `thinking` block `"Report briefly"` on the final turn). **Trap:** the start frame already carries a placeholder `stopReason: "stop"` and zero usage — mappers must only read usage/stop reason at `message_end`.
  - `assistant` at `message_end`: same fields plus real `content`, real `usage`, `stopReason: "toolUse"` (tool turn) or `"stop"` (final), `duration` (float ms), `ttft` (float ms), `completedAt` (epoch ms). Content block shapes: `{type: "toolCall", id, name, arguments}`, `{type: "thinking", thinking, summary: true, thinkingSignature (JSON string), duration}`, `{type: "text", text, textSignature (JSON string)}`.
  - `toolResult` (pruned from fixture, present raw): `{type, message: {role: "toolResult", toolCallId, toolName, content, details, isError, timestamp}}`; no usage.
- `message_update`: `{type: "message_update", assistantMessageEvent: {type, contentIndex, ...}}`. Deltas are keyed by `assistantMessageEvent.type` + `contentIndex` within the current assistant message (`contentIndex` resets per message; the thinking block was index 0 and the text block index 1 in the final message). Kinds observed: `toolcall_start`, `toolcall_delta` (12×), `toolcall_end`, `thinking_start`, `thinking_delta` (6×), `thinking_end`, `text_start`, `text_delta` (38×), `text_end`. `*_delta` frames carry a string `delta` fragment; `thinking_end`/`text_end` carry the full block `content`; `toolcall_end` carries `toolCall: {type: "toolCall", id, name, arguments}`. Concatenating `text_delta`s and `thinking_delta`s each reproduce their `*_end.content` and the matching `message_end` content block exactly (asserted in `expected-events.json`).
- `tool_execution_start`: `{type, toolCallId, toolName, args}`. `toolCallId` and `args` match the preceding `toolcall_end.toolCall.id` / `.arguments`.
- `tool_execution_update`: `{type, toolCallId, toolName, args, partialResult: {content: [{type: "text", text}], details}}`. First frame `details` is `{}`; later frames embed a large nested `details.trace` that grows per frame — noisy; mappers should not persist/render full partials.
- `tool_execution_end`: `{type, toolCallId, toolName, result: {content: [{type: "text", text}], details: {wallTimeNoticeEmitted, timeoutSeconds, wallTimeMs, access, trace}}, isError: false}`.
- `turn_end`: `{type, message (assistant message repeated), toolResults: [...]}` — duplicate data, mapper-ignorable.
- Real (non-zero) usage appears **only** on assistant `message_end` (`message.usage`); `message_start` carries an all-zero placeholder: `{input, output, cacheRead, cacheWrite, totalTokens, reasoningTokens? (final frame only), cost: {input, output, cacheRead, cacheWrite, total}}`. Fixture frames: tool turn `{input: 11605, output: 42, totalTokens: 11647, cost.total: 0.00176595}`; final `{input: 285, output: 78, cacheRead: 11520, totalTokens: 11883, reasoningTokens: 10, cost.total: 0.00012411}`. Sum across the run's assistant `message_end` frames only (never `agent_end.messages`).
- Terminal `agent_end`: exactly `{type, messages, isTerminal, yielded}` — `messages` is the full duplicated history (4 messages: user, assistant/toolCall, toolResult, assistant/thinking+text, including usage and signature fields), `isTerminal: true`, `yielded: true`. **There are no `duration`, `turns`, or `result` fields on the frame** (the spec's "terminal frame yields duration/turns" wording must be read as mapper-derived: elapsed wall time and a count of assistant `message_end`/`turn_start` frames, as omp-cosprite's mapper does).

### Nonterminal `agent_end`, malformed and unknown events

- **No nonterminal `agent_end` was observed.** Three runs were captured (fixture run above; a two-bash-call run, 163 lines; a subagent-delegation run via the `task` tool, 185 lines). Each emitted exactly one `agent_end`, as the last frame, with `isTerminal: true, yielded: true`. In the subagent run, subagent activity arrived nested inside the parent's `tool_execution_*` frames (`toolName: "task"`/`"wait"`); no separate subagent `agent_end` appeared. The `isTerminal === false` skip rule is therefore defensive/unobserved in `--mode json` print mode — keep the guard, but do not assume a nonterminal shape beyond the keys above.
- **No malformed lines:** every non-empty stdout line in all three runs parsed as JSON. Unknown-to-the-mapper (but valid) types observed: `agent_start`, `turn_start`, `turn_end`, `message_start`, `tool_execution_update`, plus `session` (spec-ignored).
- **`--output-schema` verdict: not needed and not used.** The flag exists ("Headless runs only: end the run with a yield whose data matches this schema…; adds the yield tool") but the plain run above exited `0` with a complete event stream without it. Using it would change the ending (extra yield tool) for no benefit; the tolerant mapper approach in the spec stands.

### TLS verification (Windows `curl.exe`)

- Cert: `openssl req -x509 -newkey rsa:2048 -days 1 -nodes -subj "/CN=127.0.0.1" -addext "subjectAltName=DNS:localhost,IP:127.0.0.1"` (1-day validity). Verified SANs: `DNS:localhost, IP Address:127.0.0.1`.
- Listener: minimal temporary Python HTTPS server bound to `127.0.0.1` on an ephemeral port (59865 in the recorded run), serving `GET /` → `200 {"ok": true, "authorization": <received header>}` when `Authorization: Bearer spike-token-123`, else `401 {"ok": false, "authorization": <received header or null>}`. Client: `C:\WINDOWS\system32\curl.exe` 8.23.0 (libcurl/Schannel).
- Results (all against the same listener):
  - `curl.exe --cacert <cert> -H "Authorization: Bearer spike-token-123" https://127.0.0.1:<port>/` → exit `0`, body `{"ok": true, "path": "/", "authorization": "Bearer spike-token-123"}`.
  - Same with **no** Authorization header → body `{"ok": false, "path": "/", "authorization": null}` (HTTP 401; curl still exits `0` without `-f`).
  - Same with `Authorization: Bearer wrong-token` → body `{"ok": false, "path": "/", "authorization": "Bearer wrong-token"}` (HTTP 401).
  - `curl.exe -k` with the correct token → exit `0`, body `{"ok": true, ..., "authorization": "Bearer spike-token-123"}` — `-k` fallback confirmed.
  - `curl.exe --cacert <cert>` against `https://localhost:<port>/` with the correct token → `200 {"ok": true, ...}` — the `localhost` DNS SAN verifies too.
  - `curl.exe` with neither `--cacert` nor `-k` → exit `60`, `schannel: SEC_E_UNTRUSTED_ROOT (0x80090325) - The certificate chain was issued by an authority that is not trusted` — expected for a self-signed cert, and the reason the addendum must always pass `--cacert` (with `-k` only as documented fallback).
- Bearer behaviour: the header survives TLS intact and is echoed verbatim by the server in all three token cases; the spike server enforced the check (401 on missing/wrong). The real API must likewise check the token itself — curl's exit code alone does not signal HTTP 401 (exit `0` above), so callers/tests must assert on HTTP status/body, not just curl exit code.

### Risks / notes for later tickets

- Event shapes above come from one provider/model (`openai-responses` / deepseek via commandcode, the machine's configured default). Other configured defaults may vary optional fields (`reasoningTokens` appeared only on the final frame); the mapper must treat all usage/content fields as optional and drop malformed/unknown frames.
- `tool_execution_update` partials can be multi-KB with nested trace details; do not store full partial results in live transcript state beyond a text summary.
- Signature/opaque fields (`thinkingSignature`, `textSignature`, `responseId`, `credentialId`) are present in `message_end`/`agent_end.messages`; ignore them.
- The Rust API's rcgen-generated cert (later ticket) still needs its own `--cacert` proof against `curl.exe`; this spike proves the mechanism with an openssl PEM under Schannel.
