# 05: Chat docs and help topic update

**What to build:** Update the user-facing Chat documentation and in-app Chat help topic for session resume. Document the `Session id: <uuid>` box, `Ctrl+R` disabled toggle, empty-box → fresh UUID behavior, disabled stateless mode and `(disabled — no session)` hint, trim/lowercase + format-only canonical UUID validation, invalid-refusal behavior, three-way Tab focus (Input → Session id → Transcript), Esc and click behavior, Page keys in Session id focus, and the version-1 sidecar optional `omp_session_id` / `session_disabled` fields including malformed handling and memory-only toggle behavior. Replace stale wording: the help entries for Tab (toggle input↔transcript), Esc/click surface descriptions, "one stateless omp run per message", and "no session resume"; and README Chat/Keys statements about one stateless run per message, no session resume, Tab/Esc/click surfaces. Keep docs aligned with the delivered behavior; no implementation details beyond user terms.

**Blocked by:** 04

**Status:** resolved

- [x] README Chat/Keys sections document the session id box, Ctrl+R toggle, empty-box fresh UUID, disabled stateless mode, UUID validation rule, focus/keys changes, and sidecar fields; stale stateless/no-resume wording is removed.
- [x] The in-app Chat help topic documents all the same behavior, including updated Tab/Esc/click entries, summary of one run semantics (no longer "stateless-only"), session id and Ctrl+R entries, and sidecar fields/malformed behavior.
- [x] Help-topic tests assert the new entries and the absence of stale wording.
