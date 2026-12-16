# Adding an in-app `omp` chat tab to 8bit BGM Rat — research and recommendations

> Status: research only, no implementation. Audience: maintainer of 8bit-bgm-rat.
> Primary source: how `C:\development\github\games\omp-cosprite` (a Node/React sprite
> editor) integrates `omp`, verified against its source, plus the `omp 19.7.0` CLI on
> this machine. Citations to 8bit-bgm-rat files were re-verified by reading them;
> `[UNVERIFIED]` marks anything not confirmed by running it.

---

## 1. Executive summary

**Bottom line: no localhost HTTPS server is needed — and none should be built.**

omp-cosprite, the working reference implementation, never talks to omp over HTTP,
SSE, a socket, or any SDK. Chat is a **child process spawned per message**, with
NDJSON on stdout:

```text
omp -p --mode json --model <m> --thinking <t> --approval-mode yolo \
    [--resume <absolute path to omp session .jsonl>] <prompt as one argv element>
```

Session continuity is omp’s own business: omp writes
`~/.omp/agent/sessions/<bucket-for-cwd>/<timestamp>_<session-id>.jsonl`, emits a
`session` event with the id, and resumes when handed that file path via `--resume`.
cosprite’s localhost server exists only to serve its *browser* UI to itself
(plain HTTP + WebSocket on `127.0.0.1:4777`, no TLS, no auth — see §2.5).

Like cosprite (§2.2.1), bgmrat should persist the chat tab per project, so the transcript and omp session survive restarts.

For 8bit-bgm-rat — a single-process Rust TUI — a localhost server would be pure
overhead: TLS certificates or a wrapper process, a token/auth scheme, CORS/origin
rules, and a second lifecycle to babysit, in exchange for nothing. The whole
integration fits in the standard library: `std::process::Command` (piped
stdout/stderr, null stdin), one worker thread per run, and an `mpsc` channel
drained from the existing `tick()`. **Zero new crates.**

A server only becomes relevant later if you want (a) a browser/web UI, or
(b) several clients sharing one omp session. Neither is a goal here.

**Recommended shape in one paragraph:** a sixth tab `Chat`; a dedicated
edit-focus mode that intercepts keys before the shell globals; each send spawns
one `omp -p --mode json …` run in the chosen *project folder* (not the exe’s
cwd — see §4.3) on a worker thread; NDJSON events are mapped to transcript lines
(user / thinking / text / tool / todo / result / error) and repainted because
`animating()` is true while a run is live; Esc/stop kills the child; the next
message resumes via the stored session file. Approvals in headless print mode
are effectively binary (auto-approve or stall), so ship `yolo` only behind a
clear user-visible warning/confirmation (§4.5), with a PTY terminal mode as a
possible later phase.

---

## 2. How omp-cosprite implements it (condensed, verified)

Reference tree: `C:\development\github\games\omp-cosprite\`. Its server is
Node ≥20 ESM + Express + `ws`; UI is React/Zustand. The omp-facing pieces:

### 2.1 Spawning a chat run — `server/chat.mjs`

- Allow-listed providers only: `omp` and `custom` (`CHAT_PROVIDERS`, `chat.mjs:11`).
  Unknown provider → error event, never shelled out.
- omp argv (`chat.mjs:33-36`, quoted verbatim):

  ```js
  bin  = await resolveBin('omp', 'COSPRITE_OMP_BIN');
  args = ['-p', '--mode', 'json', '--model', resolveOmpModel(this.model),
          '--thinking', resolveOmpThinking(this.effort), '--approval-mode', 'yolo'];
  const resumePath = await resolveOmpResume(this.cwd, this.sessionPath, this.sessionId);
  if (resumePath) args.push('--resume', resumePath);
  args.push(prompt);   // single argv element, never shell-quoted
  ```

- Spawn (`chat.mjs:69`): `spawn(cmd, args, { cwd, env, stdio: ['ignore','pipe','pipe'] })`
  — direct exec (no shell), stdin ignored. Before spawning it emits a
  `start` event whose `command` string redacts the prompt to `<prompt>`.
- Stdout: line-split (`lines()` in `server/agents.mjs:~93-103`), each line
  `JSON.parse`d; malformed lines silently dropped; mapper exceptions become an
  `error` event but do not kill the run (`chat.mjs:~70-77`).
- Stderr: captured but **suppressed for omp** while running (print-mode stderr
  is noise like “Working…”); on failure only the last 2000 chars are shown.
  Exit code **3 is the cost cap** and gets a dedicated message
  (“OMP stopped at this run’s cost cap (exit 3)…”, `server/omp.mjs:~147`).
  Credential-shaped failures get a sign-in hint appended
  (`COMMAND_CODE_API_KEY` / `omp login commandcode`, `omp.mjs:138-145`).
  `done` always reports `{ ok: code===0 && !stopped, interrupted, code, durationMs }`.
- Stop (`chat.mjs:101-102`): `SIGINT`, then `SIGKILL` after **2500 ms**.
  There is **no run timeout** — a hung omp hangs until the user stops it.
- Custom provider (for completeness): `SHELL -lc "<tpl with {prompt} single-quote-substituted>"`,
  stdout lines → `text_delta` (`chat.mjs:~37-40`; `SHELL` = `bash.exe` on Windows,
  `agents.mjs:9`).

### 2.2 NDJSON event mapping and sessions — `server/omp.mjs`

`OmpEventMapper` (`omp.mjs:156-270`) maps print-mode (`-p --mode json`) events
onto cosprite’s normalized stream. Handled types (`omp.mjs:184-198`):

| omp event (`type`) | Mapped to | Notes |
|---|---|---|
| `session` | `{kind:'session', id}` | captured for resume; client stores it |
| `message_update` | `text_delta` / `thinking_delta` | from `assistantMessageEvent`; payload via `delta` or `text`/`thinking` fields |
| `message_end` | `text` / `thinking` blocks + `usage` | assistant only; per-run cost/tokens summed **only** from these frames (never `agent_end.messages`) |
| `tool_execution_start` | `tool_start` | name normalized (`read→Read`, `bash→Bash`, `mcp__*` passthrough, else title-cased), 90-char input summary |
| `tool_execution_end` | `tool_result`; `todo` special-cased | todo items flattened from `result.details.phases[].tasks[]` with status remapping |
| `agent_end` | `result {costUsd,input,output,turns,durationMs,isError}` | skipped if `isTerminal === false` |
| anything else | dropped | forward-compat, but silent |

`message_end.stopReason === 'error'` (or `'aborted'` when the user didn’t stop
it) becomes the run’s `errorText`, surfaced on close. Tool-result content
blocks are flattened to text with images marked `[image]`.

**Resume validation** (`omp.mjs:9-76`): agent dir = `$PI_CODING_AGENT_DIR`, else
`$PI_CONFIG_DIR/agent`, else `~/.omp/agent`. The per-project bucket name is
recomputed from cwd (canonicalized; temp beats home; separators + drive colon
→ `-`; absolute paths get `--<encoded>--`). A stored session *path* is trusted
only if it is a `.jsonl` file directly inside that bucket; otherwise the stored
*id* is resolved to the newest `*_<id>.jsonl` in the bucket. A bare id is never
passed to `--resume`. History listing (`server/history.mjs`) additionally
re-derives the active branch by walking `parentId` links and cutting at the
last `reset_boundary`.

### 2.2.1 Chat history persistence

Cosprite keeps chat history in two layers:

1. **Client transcript (per project, `localStorage`).** Key is
   `agentSessions:<currentProject>` (`src/agentStore.ts:48`; comment at `:47` —
   one history per project folder because an omp session can only resume in the
   folder it ran in). Payload `{active, contextOn, sessions}`; each session
   persists all fields incl. `items`, `sessionId`, `sessionPath`, with
   `items.slice(-300)` only in the persisted copy (`agentStore.ts:65`). Writes
   are a trailing 400 ms debounce with silent `try/catch` (`:61-67`). On reload
   each restored session is mapped with `running: false, live: '', liveThinking:
   '', termKey: 0` (`:53`), after `parsePersistedState` migration
   (`src/lib/agentMigration.ts:66-76`; legacy `agentSessions` fallback only when
   the key ends `/workspace`; malformed JSON treated as absent).
2. **Durable omp layer.** Omp’s own `~/.omp/agent/sessions/<bucket>/*.jsonl`
   files are the authoritative full record. `GET /api/history` → `listSessions`
   (limit 60, `{id, path, title, turns, updatedAt}`; `server/history.mjs:106-128`,
   `server/index.mjs:137-138`); `GET /api/history/:id?path=` → `loadSession`
   (active branch via `parentId`, cuts at `reset_boundary`, maps messages/tool
   calls/results; `history.mjs:130-173`). The History UI
   (`src/components/AgentPanel.tsx:156-201`) shows Open tabs vs past sessions
   for the currently-open project (server `ROOT`) with title search; opening a
   past row activates an existing tab or reuses a blank chat / creates a new
   one, patching `{sessionId, sessionPath, items, title}`
   (`AgentPanel.tsx:162-173`) so the next send resumes it.

### 2.3 Binary discovery, version gate, Windows shims — `server/agents.mjs`, `server/launch.mjs`, `shared/omp.js`

- `resolveBin` (`agents.mjs:25-40`): `$COSPRITE_OMP_BIN` wins; else cached
  `where omp` (Windows; first `.exe/.cmd/.bat/.js` line) or login-shell
  `command -v omp` (8 s timeout, other platforms).
- `loginEnv` (`agents.mjs:42-50`): child env = inherited env + `FORCE_COLOR=1`;
  on non‑Windows, PATH is replaced with the login shell’s PATH (GUI-launched
  processes often have a thin PATH). No API keys are passed explicitly.
- Detection (`agents.mjs:51+`): runs `<bin> --version` (10 s timeout via
  `launch.mjs` `runCapture`), parses the semver, gates on
  `OMP_MIN_VERSION = '19.4.1'` (`shared/omp.js`); “available” requires an actual
  version response. Model catalog is **hard-coded**, not queried:
  `commandcode/deepseek/deepseek-v4.1-flash` (default) and
  `commandcode/z-ai/glm-5.3-flash`; thinking ∈ `low|high|max`, default `high`;
  unknown stored values are sanitized to defaults on both client and server
  (`shared/omp.js`, `resolveOmpModel/Thinking`).
- **Windows `.cmd/.bat` shims** (`launch.mjs:62+`): npm/bun shims cannot be
  spawned directly, so the shim file is parsed (`resolveShimTarget`), resolved
  to the Node entry it wraps, and spawned as `process.execPath <entry> …` —
  this also guarantees prompt text never passes through `cmd.exe`. An
  unparseable shim throws an error naming `COSPRITE_OMP_BIN`.

### 2.4 Project context, skills, connectors, approvals

- **cwd is everything.** Chat and terminal spawns run with `cwd = <current
  project root>` (`server/index.mjs` passes `cwd: ROOT` into `ChatRun`/`spawnPty`;
  spawn option, not an omp flag). That single choice makes omp discover the
  project’s `AGENTS.md`, pick the right session bucket, and load project skills/MCP.
- cosprite *seeds* that context at project open (`prepare()` →
  `server/workspace.mjs` `ensureWorkspace` ~L204-216, `server/skills.mjs`
  `seedSkills` ~L178-188): `.studio/agent-guide.md` always rewritten;
  `AGENTS.md` overwritten only if missing/already cosprite’s (marker
  `# cosprite workspace`), else a one-line import appended — never clobbering a
  team’s file; built-in skills seeded to `<root>/.omp/skills/<name>/SKILL.md`
  (`pixel-sprite`, `animation-cycle`, `tileset`, `sprite-from-reference`),
  never rewritten wholesale (only stale CLI-path/format references patched).
- Connectors are just omp’s MCP config: cosprite edits `<root>/.omp/mcp.json`
  and `<agentDir>/mcp.json` (`mcpServers`, transports `http|sse`)
  (`server/connectors.mjs`) — no MCP client of its own. [UNVERIFIED by
  execution that omp loads these files from cwd on the next run; code assumes it.]
- Per-message prompt (`server/prompt.mjs:9-48`): skill heads (`Use the <skill>
  skill.` for omp, relying on native discovery), then the user text, then tail
  blocks — project/engine folder map, referenced assets, rendered PNG previews
  written to `<root>/.studio/refs/` (absolute paths listed, “look at them with
  your Read tool”), attached-image absolute paths. Images travel as **paths in
  text**, not multimodal payloads. Client adds a `[Studio context: open=…,
  frame=…, layer=…, selection=…]` prefix when enabled.
- No `--system-prompt`, no `--tools` restriction: omp defaults + context files.
- **Approvals:** chat = `--approval-mode yolo` (auto-approve everything; UI
  status literally says “runs every tool without asking”). Interactive approval
  prompts are impossible in this mode because stdin is ignored. The separate
  **Terminal mode** runs the real TUI in a PTY via `@lydell/node-pty`
  (fallback `node-pty`) with `--approval-mode write` (`agents.mjs:121-126`,
  `spawnPty` :134+), `TERM=xterm-256color`; xterm.js ↔ PTY bytes over `/pty`.

### 2.5 Transport (only needed because cosprite is a browser app)

`server/index.mjs:254` plain `http.createServer` — **no TLS anywhere** (no
mkcert/self-signed in repo), no auth tokens. Default `127.0.0.1:4777`
(`server/address.mjs:4-5`; `--host/--port` > `COSPRITE_*` > `STUDIO_*` > default).
Guards (`server/security.mjs`): Host allowlist (blocks DNS rebinding), Origin
must be ours for non-GET and for WS upgrades, sandbox CSP/`nosniff` on served
workspace files. Non-loopback bind prints a warning (anyone reachable controls
your agents/shell). Chat events broadcast to all `/ws` clients, filtered by
`chatId` client-side; runs keyed by `chatId` in a `Map`; switching project
stops all runs (`index.mjs:367-369`). Dev mode: Vite 5173 proxies
`/api,/ws,/pty` to the server (`vite.config.ts:9-16`).

### 2.6 Testing seam

`tests/omp.test.js` drives the real server+WS against a **fake omp** Node
script chosen via `COSPRITE_OMP_BIN`, with `PI_CODING_AGENT_DIR` pointed at a
temp dir; the fake records argv and replays scripted NDJSON from a plan file.
No live omp, no network. This is the pattern to copy (§4.7).

### 2.7 Observed `omp` CLI facts (this machine)

- Binary: `C:\Users\dana_\AppData\Local\omp\omp.exe` (~319 MB PE32+ x86‑64);
  `omp --version` → **`omp/19.7.0`**. Also present: npm `opencode` (unused by cosprite).
- `--mode=<text|json|rpc|acp|rpc-ui>`; `-p/--print` non-interactive;
  `-r/--resume=<id-prefix|path|picker>`, `-c/--continue`, `--restore`,
  `--session-id=<uuid>`, `--session-dir`, `--no-session`; `--cwd`, `--add-dir`;
  `--approval-mode=<always-ask|always-ask-cached|write|yolo>`, `--auto-approve`;
  `--model`, `--thinking=<off|minimal|low|medium|high|xhigh|max|…>`, `--tools`,
  `--system-prompt`/`--append-system-prompt`, `--max-cost`, `--max-time`.
- Subcommand `acp`: “Run omp as an ACP (Agent Client Protocol) server over stdio”.
  **No `serve` subcommand** exists in the help listing; `omp rpc --help` falls
  through to main help (long-lived mode is `--mode rpc`, not a subcommand).
  The `rpc`/`acp` wire protocols were **not exercised** [UNVERIFIED].
- Sessions on disk (verified by listing + counting event `type`s only, no
  content read): `~/.omp/agent/sessions/--C--development-…--/<ISOts>_<uuid>.jsonl`;
  harness types include `session`, `message`, `model_change`,
  `thinking_level_change`, `custom`, `title`.
- User config `~/.omp/agent/config.yml` defaults include
  `commandcode/deepseek/deepseek-v4.1-flash:high` — matching cosprite’s
  hard-coded default. cosprite never calls `omp models`.

---

## 3. Fit analysis for 8bit-bgm-rat

Verified baseline: Rust edition 2024; deps are `ratatui 0.30.2`, `serde/serde_json`,
`flate2`, `rand`, `thiserror`, `anyhow`, `pyxel-core` (git, `sdl2_static`)
(`Cargo.toml`). No tokio/async/network/HTTP crates; **no `std::process::Command`
anywhere in `src/` yet** (grep-verified). Single-threaded poll/dispatch/draw loop
(`src/ui/session.rs:13-36`): `event::poll(16ms)` → on timeout `app.tick()` +
redraw **only if** `app.animating()`; key/mouse events dispatch then redraw.

| Aspect | Fit |
|---|---|
| Transport | Excellent. `Command` + pipes + `std::thread` + `mpsc` is all std; `serde_json` (already a dep) parses NDJSON. No new crates, no async runtime inside a 16 ms poll loop. |
| Tab addition | Mechanical, already precedented: `Tab` enum (`src/ui/screen.rs:14`), `Tab::ALL` (:24), `label()` (:45), `screen()` (:56), `Screen` (:69), `SCREENS` registry (:89), `Screen::tab()` (:135); state field on `App` (`src/ui/app.rs:44-112`); `handle_page_key` arm (`src/ui/input.rs:140`); draw fn; mouse actions (`src/ui/mouse.rs`); update the five-tab tests (`src/ui/shell.rs:210`, `src/ui/app/tests/shell_render.rs:135`, plus `brackets_wrap_across_all_five_tabs` in `app/tests/input.rs:32`). |
| Event shapes | NDJSON types map cleanly onto transcript lines (thinking dim, text, tool cards, todos, result, error) — same mapping cosprite proves in production. |
| Test seam | Precedent exists: `Audio` trait injected into `App`, faked by `RecordingAudio` (`src/ui/test_support.rs:44+`). A `ChatRunner` trait fits the same pattern. |

**Key gaps to design around (all verified in-tree):**

1. **Input interception.** Dispatch order in `handle_key` (`src/ui/input.rs:21`)
   is: dialog → song-info/help overlays → Alt globals → **Ctrl globals**
   (`Ctrl+Q/S/N/Z/Y`, :52-84) → bare `?` help (:90) → tracker/generator overlays →
   bare `[`/`]` tab switching (:108-118) → `handle_page_key`. A chat edit field
   that loses to any of these swallows `?`, `[`, `]`, and Ctrl keys. Chat focus
   must be checked **early** (right after dialog, before Ctrl globals) — or
   chat must be modeled like the existing overlays and still beat `?`/`[`/`]`.
2. **Repaint.** `animating()` (`app.rs:279`) = audio playing or status visible;
   `tick()` (:289) currently only expires the status line. Streamed output
   arriving on a channel won’t repaint unless `tick()` drains the channel **and**
   `animating()` returns true while a run is active. The 16 ms poll already
   bounds latency; no times/sleeps needed for ordering (channel order is the barrier).
3. **No thread/channel infrastructure on `App` today** — the runner handle,
   receiver, run state (started-at, session id/path, token/cost totals) are all new fields.
4. **Child stdio must never inherit the TUI terminal.** stdin must be `Stdio::null()`
   (an inherited/piped-but-unwritten stdin either steals keystrokes or blocks);
   stdout/stderr `piped()`. On Windows also suppress the console window
   (§6, `CREATE_NO_WINDOW` via `CommandExt`).
5. **Working directory ≠ repo.** `App.dir` = `std::env::current_dir()`
   (`src/main.rs:80-84`), and `build-release.bat:8-9` copies the exe to
   `C:\development\github\games\8bit-bgm-rat-exe\` where user songs live — so at
   runtime cwd is typically the *exe folder*, not this repo. Spawning omp there
   would make omp edit song files, not source. The repo path must be resolved
   and passed explicitly (§4.3).
6. **No hot rebuild/restart.** omp edits source in the repo; the running exe
   cannot be replaced (Windows locks it — the release copy would fail) and the
   process won’t pick up new code. UX must say so and offer a build path (§4.6).
7. **Cleanup on quit/panic.** Quitting (Ctrl+Q), panicking, or dropping the app
   must not orphan a running omp (which could still be writing files). `main.rs`
   already has a panic-hook/terminal-restore guard; the child needs kill+wait on
   the quit path too. Dropping a `Child` does **not** kill it in Rust std.
8. **Scrollback in a small content area.** At a typical 24-row terminal the
   content rect is ~20 rows minus chrome. `TextField` (`src/ui/widgets/text_field.rs`)
   is single-line only (char cursor, Commit/Cancel outcomes) and there is **no
   bracketed paste** enabled in `main.rs` — paste arrives as key events (fine for
   single-line; multi-line paste would need care). Transcript rendering needs
   wrap + follow-tail + scroll offset, and mouse wheel needs a new `ListId`
   variant (`src/ui/mouse.rs:48`).
9. **Sixth tab width.** `tab_rects` (`src/ui/shell.rs:86-98`) truncates silently
   when a label would exceed the row — at narrow widths `Export` (last today)
   could be pushed off by a 6-char `Chat` label. Keep the label short and
   re-check the 100-column test + an 80-column case.

---

## 4. Recommended design

### 4.1 Transport: direct child process, one run per message

```text
omp -p --mode json --model <m> --thinking <t> --approval-mode <mode> \
    [--resume <abs session .jsonl>] <prompt>
```

- Spawn on a **dedicated worker thread**: `Command::new(omp_bin)` with
  `.current_dir(project_root)`, `.stdin(Stdio::null())`,
  `.stdout(Stdio::piped())`, `.stderr(Stdio::piped())`,
  `.env("FORCE_COLOR","1")` optional, Windows `creation_flags(CREATE_NO_WINDOW)`.
  Take `child.stdout` into a `BufReader::lines()` loop on the worker (or a
  reader thread) forwarding each line over `mpsc` as raw `String`s; the IO
  thread parses JSON (pure, unit-testable) into `ChatEvent`s.
- Stop needs access to the `Child` while the reader blocks on the pipe: keep
  the child in `Arc<Mutex<Option<Child>>>` shared between `App` and the worker
  (take stdout *before* sharing). Stop = lock, `child.kill()`, then `wait()`
  (reap so no zombie/lock lingers). Rust std has no SIGINT-to-child equivalent;
  `kill()` is `TerminateProcess` on Windows — blunt, but it is the only std
  primitive. Whether omp leaves its session `.jsonl` consistent after a hard
  kill is [UNVERIFIED] — spike it (§5 Phase 1); cosprite’s graceful path is
  SIGINT → SIGKILL@2.5 s, which Rust std cannot replicate directly.
- Mark `running` from send until the worker reports `Done`; `animating()`
  returns true while running (plus brief drain grace). Esc or a Stop action
  while focused cancels; sending again while running is either disabled
  (cosprite does this client-side) or stops-then-starts (cosprite does this
  server-side) — pick disabled-first for v1 simplicity.
- Stderr: accumulate in a bounded tail (keep last ~2000 chars, like cosprite).
  Suppress while omp runs; surface only on failure, merged with the mapper’s
  error text. Exit code **3 = cost cap** → dedicated message; regex-match
  credential failures → append the `COMMAND_CODE_API_KEY` / `omp login …` hint
  (port cosprite’s `AUTH_RE` idea, `omp.mjs:138-145`).
- Optional watchdog: none in cosprite. Recommend at least a visible elapsed
  timer and an easy stop; a configurable max-duration kill is a Phase-4 decision.

### 4.2 Session state

Store per chat tab: `omp_session_id: Option<String>`, `omp_session_path:
Option<PathBuf>`, plus accumulators. On the `session` NDJSON event, record the
id. For the next send, resolve id → file the way cosprite does (validated path
inside the project’s bucket wins; else newest `*_<id>.jsonl`), then pass
`--resume <path>`. Reimplementing bucket encoding in Rust is ~30 lines
(canonicalize cwd; temp/home/absolute cases; `[\\/:]→-`) — identical rules to
`omp.mjs:33-43`, but note the fragility (§6). Alternative to spike:
`--session-id <uuid>` (“open the session with this ID, or start one under it”)
— if omp resumes by id within the same cwd bucket across processes, this
deletes the bucket-encoding code entirely [UNVERIFIED semantics].

Persistence — per project, mirroring cosprite (§2.2.1); **do persist the transcript**:

- **Do** persist: the transcript (see below), omp session id/path, project-root override, model/thinking
  choices. 
- **Per-project transcript store:** `<project_root>/.bgmrat-chat.json`, written
  atomically via the existing `storage::atomic` helper (`src/storage/atomic.rs:10`),
  holding `{active, sessions: [{id, title, items, omp_session_id,
  omp_session_path, model, thinking}]}`. Mirror cosprite’s bound: truncate the
  `items` tail on save (e.g. last 300 items) so the file can’t grow unbounded;
  reset `running`/in-flight state on load; tolerate a missing/malformed file by
  starting empty, and surface write errors on the status line rather than
  silently swallowing them (repo standards — unlike cosprite’s silent catch,
  §2.2.1). Write at natural points (after send, after run done, on close tab,
  on quit) — the TUI already has a tick/quit path, so no debounce is needed.
- **Keep the split:** the transcript copy lives in the project folder;
  `.bgmrat-settings` holds only the project-root pointer/prefs; omp’s own
  `.jsonl` remains the durable full-fidelity source used for `--resume` and the
  optional future History listing (cosprite-style `listSessions` is Phase 4).
- Where: `.bgmrat-settings` lives in `App.dir` (`SettingsStore::new(dir.join(SETTINGS_FILE_NAME))`,
  `app.rs:121`; name at `src/storage/paths.rs:16-17`) — which at runtime is the
  exe folder. That’s acceptable for app prefs but **wrong place for per-repo
  chat state**. The transcript store above lives at
  `<project_root>/.bgmrat-chat.json`, next to the repo it belongs to;
  `.bgmrat-settings` (in the exe folder) holds only the project-root *pointer*
  (last-used repo path) and app prefs — never the transcript or omp session state. ⚠️ Settings schema is strict:
  `SETTINGS_VERSION = 1` and `validate()` rejects other versions
  (`src/model/settings.rs:13,49-57`); adding fields needs a version bump with
  v1 acceptance, or old files silently fall back to defaults (incl. octave).

**Why not key chat history by the saved song filename?**

Considered alternative: a per-song sidecar named after the saved stem, e.g.
`<stem>.chat.json`. Rejected as the **primary key** for v1 — key on the
project folder instead:

1. Mutable/absent: `filename: Option<String>` (`src/ui/app.rs:58`) is `None`
   for new/untitled songs (`src/ui/document.rs:110-111`; status `untitled`,
   `src/ui/status.rs:56`); Save As changes it, old file untouched, no
   exists-check (`src/ui/document.rs:170-182`); Songs-page rename is
   file-only, doesn't update open `filename` (`src/ui/dialog.rs:248-257`).
   Needs hooks/migration on untitled→save/Save As/rename or history forks.
2. No stable id: header is only `format`/`version`
   (`src/model/song.rs:12-14,193-201`); identity is the stem in `App.dir`
   (`src/storage/paths.rs:29-31`; templates: "no path and no song id",
   `src/storage/template.rs:3`) — same stem elsewhere would collide centrally.
3. Scope mismatch: omp resumes only in its cwd bucket (§2.2); chat cwd is
   the repo, songs live in `App.dir` (`src/main.rs:82-83`, usually separate
   `8bit-bgm-rat-exe\`, `build-release.bat:7-8`). Switching songs shouldn't
   break multi-turn dev chat.
4. Save As is unvalidated free text (`src/ui/dialog.rs:89-92`,
   `src/ui/widgets/text_field.rs:44-45`); `song_path` just joins dir+name
   (`src/storage/paths.rs:29-31`) — a sidecar path inherits that.

**Recommended compromise:** keep `<project_root>/.bgmrat-chat.json`, record
optional `song: Option<String>` (stem or `None`) per session/header for
association/filtering as metadata only. Per-song sidecars, if ever wanted,
need explicit move/delete hooks on save-as/rename/delete. (Benefit: a
sidecar travels with a copied song — but then transcripts live in the
songs folder, not the repo, and the same hooks are still required.)

### 4.3 Project-root resolution (the cwd trap)

- Add an explicit, persisted **“project folder”** setting (shown in the tab
  header/banner). Resolution order: explicit setting → `App.dir` **only if** it
  (or an ancestor) contains `Cargo.toml` → unset (chat disabled with a banner:
  “Set the project folder to use omp chat”).
- Spawn with `current_dir(<project_root>)` and also pass `--cwd <project_root>`
  belt-and-braces (flag exists; cosprite relies on spawn cwd alone).
- Guard: if the resolved root equals the exe’s directory and contains no
  `Cargo.toml`, refuse to run against it. Show the resolved path in the UI
  status line so mistakes are visible before omp edits anything.

### 4.4 Prompt context

Prefix like cosprite’s studio context, in plain text (it lands in omp’s
transcript; keep it short and stable):

```text
[bgmrat context: tab=Song song=retro-invaders/caravan.bgmrat.json (dirty) dir=<project_root>]

<user prompt>
```

Rely on the repo’s `AGENTS.md` for build/format knowledge (it exists at repo
root) — do **not** generate or overwrite it from the app. Optionally seed a
tiny `<repo>/.omp/skills/bgmrat/SKILL.md` later (build commands, test command,
“never hand-edit generated JSON”) — only if prompts prove to need it; AGENTS.md
first. Referenced-file chips can come later; v1 is text-only.

### 4.5 Permissions / approvals — decide explicitly, don’t drift

In `-p --mode json` there is no human in the loop: tools either auto-run or
the run stalls waiting for an answer nobody can give (stdin is null).

- `--approval-mode yolo`: omp can edit **any file in the repo**, run shell
  commands, etc. This is cosprite’s chat choice.
- `--approval-mode write`: interactive TUI semantics; in print mode [UNVERIFIED]
  it likely stalls on first write needing approval — do not ship blind.
- `always-ask` (default): same stall risk in headless mode [UNVERIFIED].

Recommendation: v1 offers yolo **only** behind an explicit, persisted
acknowledgement shown in the tab (“omp can edit files and run commands in
<project_root> without asking — [ ] I understand” + per-send summary), and
after each run show a **changed-files summary** (`git status --porcelain` /
`git diff --stat` in the project root, captured by bgmrat itself) so the user
sees exactly what omp touched. A read-only/first-phase alternative —
`--approval-mode write` in a PTY terminal tab — is the cosprite “Terminal
mode” pattern and the right Phase-4 if yolo feels too sharp.

### 4.6 Rebuild & restart UX

The running `bgmrat.exe` cannot be replaced while it runs (Windows lock), and
`build-release.bat` copies to the exe folder. So after omp edits source:
the user must quit, run `build-release.bat`, relaunch. v1: after a run that
changes any `.rs`/`Cargo.toml` file (from the §4.5 git summary), show a hint
line: “Source changed — quit, run build-release.bat, relaunch to use it.”
Optional Phase-4 action: a “Build & restart” button that spawns a detached
helper (`.bat`) which waits for bgmrat to exit, builds, copies, and relaunches
— nice-to-have, deliberately out of v1 scope. Note omp itself can run
`cargo build --release` / `cargo test` in the repo if the prompt asks (yolo).

### 4.7 UI / input sketch

- **Focus mode is the core design constraint.** Add `chat_focus: bool` (or an
  input-mode enum) checked in `handle_key` immediately after the dialog check
  and **before** Ctrl globals and bare `?`/`[`/`]`. While focused: printable
  chars append (reuse `TextField` semantics), `?`,`[`,`]`, Ctrl combos are
  literal text (except the documented escapes below), `Esc` = stop run if
  running else leave focus, `Enter` = send, `Tab` = leave focus (toggle).
  Typical text keys still work because they’re checked first; shell shortcuts
  resume when unfocused. Document this in the tab footer and help.
- **Single-line input first** (reuse `TextField`, `src/ui/widgets/text_field.rs`):
  no bracketed paste exists, so multi-line paste/editing is a new widget +
  paste-mode enablement — defer. Long prompts wrap/search later if needed.
- **Transcript**: Vec of lines/items rendered word-wrapped in the content rect,
  follow-tail by default, scroll offset via `PageUp/PageDown` (unfocused) and a
  new `ListId::ChatTranscript` mouse-wheel variant. Line kinds mirror cosprite:
  user, thinking (dim, collapsible later), text (markdown not rendered in v1 —
  plain wrapped text), tool (`name summary` + expandable result later), todo,
  result summary (cost/tokens/duration when present), error (red). A spinner/
  elapsed indicator reuses the existing status-line pattern.
- **Availability check at tab open** (and a refresh key): resolve omp
  (`BGMRAT_OMP_BIN` env → `where omp` → `%LOCALAPPDATA%\omp\omp.exe` fallback —
  this machine’s canonical spot), run `--version` on the worker thread with a
  timeout, show version or a clear “omp not found — install it or set
  BGMRAT_OMP_BIN” error inside the tab. Model/thinking selectors: fixed
  defaults in v1 (e.g. omit `--model`=`omp` default, or pin cosprite’s two);
  selectors are a small follow-up using the same hard-coded-catalog approach.
- **Tests**: trait seam + fake.

  ```rust
  pub trait ChatRunner {
      fn run(&mut self, req: ChatRequest) -> Result<Box<dyn Iterator<Item = ChatEvent>>, ChatError>;
      fn stop(&mut self);
  }
  ```

  Fake emits scripted NDJSON/event sequences (success, tool call, error exit,
  exit 3, stop-mid-stream). Tests in `src/ui/app/tests/chat.rs` (register in
  `app/tests/mod.rs`), following `RecordingAudio` precedent (`test_support.rs:44`).
  No live omp in tests; an optional ignored integration test can point
  `BGMRAT_OMP_BIN` at the real binary (cosprite pattern).

---

## 5. Phased implementation plan

| Phase | Work | Files / symbols touched |
|---|---|---|
| **0 — Spike** (no app code) | By hand in this repo: `omp -p --mode json --model <m> --thinking high --approval-mode yolo "say hello and list the tabs"`; save raw NDJSON. Check: event schema on 19.7.0 vs §2.2 table; does `--session-id <uuid>` resume across processes (vs `--resume <path>`); `write` vs `yolo` in print mode (stall?); hard-kill mid-run → session file intact?; bucket dir name for this repo path. Record answers in the spec. | throwaway only; findings into `.scratch/omp-chat-tab/spec.md` |
| **1 — Pure `chat` module** | `src/chat/mod.rs`, `event.rs` (NDJSON → `ChatEvent` mapper, mirroring `OmpEventMapper`), `runner.rs` (`ChatRunner` trait + real `OmpRunner`: resolve bin, `--version` check, spawn, pipe reader, stop/kill+wait), `session.rs` (bucket encoding + id→path resolver, or `--session-id` per spike), `prompt.rs` (context prefix builder). Unit tests with canned NDJSON lines. | new `src/chat/**`; no UI changes |
| **2 — Tab + plumbing** | `Tab::Chat` + `Screen::Chat` + `SCREENS` entry (`screen.rs`); `chat_focus` interception early in `handle_key` (`input.rs:21` area) + `handle_page_key` arm (`input.rs:140`); `App.chat: Option<ChatState>` field (`app.rs:44` struct); drain receiver in `tick()` (`app.rs:289`) + `animating()` includes `chat_running` (`app.rs:279`); render fn `ui/chat.rs` (transcript + input line + status); `ListId::ChatTranscript` (`mouse.rs:48`); child cleanup on quit path (`session.rs` loop + `App::request_quit`); per-project transcript load/save at natural points (§4.2). Update five-tab tests (`shell.rs:210`, `shell_render.rs:135`, `input.rs:32`). | `screen.rs`, `app.rs`, `input.rs`, `mouse.rs`, `session.rs`, new `ui/chat.rs`, `ui/mod.rs`, tests |
| **3 — Settings, safety, build hint** | Project-root setting + resolution/banner (§4.3); settings v2 migration (`model/settings.rs`, `storage/settings.rs`); yolo acknowledgement gate (§4.5); post-run `git status/diff --stat` summary + “source changed → build-release.bat” hint (§4.6); `.bgmrat-chat.json` per-project transcript persistence (§4.2). | `model/settings.rs`, `storage/*`, `ui/chat.rs`, `src/chat/*` |
| **4 — Polish & docs** | Model/thinking selectors; optional cosprite-style History listing/reopening of omp sessions from `~/.omp/agent/sessions/<bucket>` (basic per-project transcript persistence ships in Phases 2–3, §2.2.1); optional PTY terminal mode; watchdog timeout setting. Docs: README manual section, in-app help topic (`src/ui/help_topics*.rs` — new `help_topics_chat.rs` following the split-file convention), spec tracking in `.scratch/omp-chat-tab/{spec.md,issues/}`. | help files, `README.md`, `.scratch/omp-chat-tab/` |

Order rationale: Phase 1 proves the protocol against the real 19.7.0 binary
before any TUI surgery; Phase 2 is the smallest shippable tab; settings/
approvals layer on without reworking the runner; the optional cosprite-style History listing is a Phase-4 add-on.

---

## 6. Risks & open questions

| # | Risk / question | Status |
|---|---|---|
| 1 | Exact NDJSON schema on omp 19.7.0 vs cosprite’s mapper assumptions (field names `delta`/`text`, `result.details.phases`, `isTerminal`, usage shape) | [UNVERIFIED] — Phase-0 spike captures ground truth; mapper must tolerate unknown events |
| 2 | `--session-id <uuid>` cross-process resume semantics (same bucket? needs cwd?) vs `--resume <path>` | [UNVERIFIED] — spike decides; bucket-encoding in Rust is the fallback |
| 3 | Session-bucket encoding parity with omp (canonicalization, temp/home precedence, drive letters) | Fragile by construction (cosprite replicates omp-internal rules); wrong bucket ⇒ resume silently starts fresh |
| 4 | Approval modes in `-p --mode json`: does `write`/`always-ask` stall, error, or auto-deny? | [UNVERIFIED] — spike; v1 assumes yolo-or-nothing |
| 5 | omp launched from a TUI process on Windows: PATH (GUI shells vs terminal), `%LOCALAPPDATA%\omp\omp.exe` fallback, API-key/auth inheritance (`COMMAND_CODE_API_KEY`, omp’s own store under `~/.omp/agent`) | cosprite mitigates via login-shell PATH (non-Windows only) + `where`; Rust side: probe `where omp`, then LOCALAPPDATA path; surface `--version` result in-tab |
| 6 | Child-process hygiene: kill on quit/panic; orphan omp still writing files after exit; zombie reaping | `Child` drop ≠ kill — explicit kill+wait on quit path; panic guard in `main.rs` must also stop the runner |
| 7 | Windows console flash for a console-subsystem child | Mitigate with `CommandExt::creation_flags(CREATE_NO_WINDOW)` [UNVERIFIED visual result] |
| 8 | No timeout (cosprite has none): hung run occupies the tab until stopped | Mitigate: elapsed timer + Esc stop; consider configurable cap in Phase 4 |
| 9 | Prompt visible in process list (argv) | Accepted trade-off (shell-quoting a prompt is worse); never put secrets in prompts |
| 10 | Cost: exit 3 = `--max-cost` cap hit; long runs bill the user’s Command Code account | Surface cost/tokens from `result` events; consider `--max-cost` setting later |
| 11 | omp version floor (cosprite gates ≥19.4.1; machine has 19.7.0) | Gate on parsed `--version` with a clear update message; don’t hard-fail older (mapper is tolerant) — warn |
| 12 | Security posture: yolo omp can edit/run anything in the repo (and, via shell, the machine) | Acknowledgement gate + changed-files summary (§4.5); never default-enable |
| 13 | Settings strict-version trap when adding fields (§4.2) | Bump `SETTINGS_VERSION` with v1 migration, or keep chat prefs out of `.bgmrat-settings` |
| 14 | Transcript fidelity (display, not persistence): markdown/tool-input expansion, image refs | Deferred; plain wrapped lines in v1 — transcript persistence itself is not deferred (§4.2) |
| 15 | Transcript store corruption/write failure (disk full, concurrent edits, malformed `.bgmrat-chat.json`) | Atomic write via `storage::atomic`; tolerate missing/malformed file by starting empty; surface write errors on the status line |

---

## 7. Reference table

### omp-cosprite (`C:\development\github\games\omp-cosprite\`)

| File | Role for this research |
|---|---|
| `server/chat.mjs` | One-process-per-message spawn: exact argv (`:33-36`), `spawn(...pipe...)` (`:69`), stop SIGINT→SIGKILL@2.5 s (`:101-102`), stderr/exit-3/auth-hint error handling |
| `server/omp.mjs` | `OmpEventMapper` NDJSON mapping (`:156-270`); agent-dir + bucket encoding + resume validation (`:9-76`); auth hint / cost-cap text (`:138-147`) |
| `server/agents.mjs` | `resolveBin` (`:25`), `loginEnv` (`:42`), `detectProviders` `--version` gate (`:51`), PTY args `buildPtyArgs` (`:121`), `spawnPty` (`:134`), `lines()` splitter (~`:93`) |
| `server/launch.mjs` | Windows `.cmd/.bat` shim → Node entry resolution (`resolveLaunchTarget` `:62`); `runCapture` with timeout + `windowsHide` |
| `server/prompt.mjs` | Prompt assembly: skill heads, project tail, rendered refs, image paths (`buildPrompt` `:9-48`) |
| `server/history.mjs` | History backend + persistence source: `listSessions` (limit 60)/`loadSession` active-branch rebuild/resume-target from omp `.jsonl` (`:106-173`), served at `/api/history` (`server/index.mjs:137-138`) |
| `server/skills.mjs` / `server/connectors.mjs` | Seeding `.omp/skills/*/SKILL.md`; editing `.omp/mcp.json` (project + user) |
| `server/workspace.mjs` | `ensureWorkspace` AGENTS.md/agent-guide seeding (~`:204-216`) |
| `server/index.mjs` | HTTP+WS server, `chat:send/stop` handling (`:271-290`), project switching stops runs (`:367-369`), listen (`:380`) |
| `server/security.mjs` / `server/address.mjs` | Host/Origin guards, file CSP; default `127.0.0.1:4777`, env precedence |
| `shared/omp.js` | Hard-coded model catalog, thinking ladder, `OMP_MIN_VERSION='19.4.1'`, install hints, version parse |
| `src/agentStore.ts` / `src/lib/api.ts` | Client session state, `sendPrompt` (`:149`), `chat:event` reducer (`:190-233`), WS reconnect/queue |
| `src/components/AgentPanel.tsx` | Chat vs Terminal(PTY) UI; yolo status text (`:599`); Term xterm↔PTY (`:220,240`); History UI — Open vs past sessions, search, open-to-resume patch (`:156-201`, open `:162-173`) |
| `src/lib/agentMigration.ts` | Persisted client chat migration/parsing for the localStorage layer: `parsePersistedState` legacy-key fallback + malformed-JSON handling (`:66-76`), provider/model/thinking normalisation (`:30-61`) |
| `tests/omp.test.js` | Fake-omp test seam (`COSPRITE_OMP_BIN` + plan-file NDJSON replay) |

### 8bit-bgm-rat (`C:\development\github\games\8bit-bgm-rat\`)

| File | Role |
|---|---|
| `Cargo.toml` | Edition 2024; ratatui 0.30.2, serde/serde_json, thiserror/anyhow; no async/network/process deps |
| `src/main.rs` | Terminal setup/guard/panic restore; `App.dir = current_dir()` (~`:80-84`); no bracketed paste |
| `src/ui/session.rs:13-36` | Poll(16 ms) → tick-if-timeout → redraw-if-`animating()` loop |
| `src/ui/screen.rs` | `Tab` (`:14`), `ALL` (`:24`), `label` (`:45`), `screen` (`:56`), `Screen` (`:69`), `SCREENS` (`:89`), `Screen::tab` (`:135`) — add the 6th tab here |
| `src/ui/app.rs:44-112` | `App` fields (add chat state here); `:279 animating()`, `:289 tick()` |
| `src/ui/input.rs:21,140` | `handle_key` dispatch order (chat focus must intercept early); `handle_page_key` tab arms |
| `src/ui/shell.rs:86-98,210` | `tab_rects` truncation behavior + five-label test |
| `src/ui/mouse.rs:48` | `ListId` enum — add transcript variant |
| `src/ui/widgets/text_field.rs` | Single-line field widget to reuse for v1 input |
| `src/ui/test_support.rs:44` | `RecordingAudio` — precedent for the `ChatRunner` fake |
| `src/model/settings.rs` / `src/storage/paths.rs:16-17` | `.bgmrat-settings` (strict v1, octave only) — migration needed for new prefs |
| `src/ui/help_topics*.rs`, `README.md`, `.scratch/<slug>/` | Where docs/spec tracking belong |
| `build-release.bat:8-9` | Copies exe to `…\8bit-bgm-rat-exe\` — why runtime cwd ≠ repo, and why no hot-swap |

*End of research. Recommended next step: the Phase-0 spike (§5), recording the
19.7.0 NDJSON capture and the `--session-id` vs `--resume` answer in
`.scratch/omp-chat-tab/spec.md` before writing runner code.*
