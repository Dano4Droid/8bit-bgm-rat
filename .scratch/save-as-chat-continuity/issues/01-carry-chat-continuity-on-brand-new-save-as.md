# 01: Carry chat continuity on brand-new Save As

**What to build:** Saving the open song under a brand-new name through Save As carries the live conversation, omp session id, disabled state, and drafts to the new song, moves the history sidecar, and lets an active agent run continue without interruption. The target owns the carried chat/session and reopens with them; the original song file remains and reopens with a fresh conversation. Save As onto an existing song file keeps today’s stop-and-reset behavior, and Save As onto the bound name remains a plain save. Apply the same policy to UI and API Save As, including summary routing, edge cases, failure behavior, and documentation.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Save As onto a brand-new song name carries the transcript/history, session id, disabled flag, prompt-input draft, and session-id box draft; updates the target binding and clears the dirty flag; moves the source sidecar to the target name.
- [ ] Reopening the target restores the carried history and session state; reopening the original song starts fresh because its sidecar moved away.
- [ ] An active agent run continues through a carried Save As with no stop and no “Run interrupted” entry; the next send still uses the same session id or stays stateless when disabled.
- [ ] Save As onto an existing song file stops an active run, resets the target sidecar, binds fresh/enabled/empty, and keeps previous-song summary routing; Save As onto the bound name remains a plain save.
- [ ] A target sidecar with no target song file is treated as a brand-new target and replaced or removed; a source with no sidecar creates no target sidecar during the Save As operation itself (manual Save As waits for the next history write; an API-origin carry’s summary recording creates it).
- [ ] A malformed source sidecar stays preserved under the source and Save As binds the target fresh/enabled/empty, usable; an untitled song with no bound source follows the existing reset path.
- [ ] A carried Save As sidecar-move failure leaves the song saved and bound, keeps the conversation/session/drafts/active run live, returns an error to the API caller/UI, adds no transcript error entry, resets nothing, and records no failed-operation summary.
- [ ] For a successful API-driven carried Save As, the Save As summary and later operation summaries from that run record live into the target history/sidecar with carried session state; malformed-source Save As writes no summary over the preserved corrupt sidecar.
- [ ] The carried Save As API response JSON shape is unchanged and contains no internal carried marker.
- [ ] In-app Chat help and README Save As/active-song-change text describe the new brand-new carry (including continued run) and overwrite-existing reset cases; existing tests pinned to the old reset contract are updated to the new behavior.
