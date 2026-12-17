Status: ready-for-agent

# Save As Chat Continuity — Carry the Chat to a New Song Name

## Problem Statement

When a composer asks the chat agent to make song changes and the agent saves its work under a new name with Save As, the Chat tab abruptly ends the agent's active run, clears the in-memory conversation, and binds a fresh omp session id. The next message starts a new omp session with no memory of the previous one.

This matches the current Save As specification, but it conflicts with the agent workflow: Save As is a routine final persistence step after making changes. Saving to a new name should not make the live conversation or session disappear.

Saving onto an existing song is different: the overwritten song already has its own identity and history, so Save As must not silently adopt the live conversation as that song's conversation.

## Solution

Save As onto a brand-new song name carries the live conversation to the new name. The active agent run continues, the same omp session id and disabled state follow the conversation, and any unsent prompt-input draft and uncommitted session-id box draft are kept. The history sidecar moves from the old song name to the new one; the original song file stays in place and reopening it starts a fresh conversation.

Save As onto an existing song file keeps today's behavior: the active run stops and the target binds a fresh, enabled, empty conversation after its sidecar is reset. Saving onto the bound name remains a plain save.

Save As from an untitled song with no bound source song is not a carry and keeps the existing fresh-binding path.

This policy applies equally to Save As invoked by the chat agent through the API and Save As invoked manually through the UI.

## User Stories

1. As a composer, I want Save As onto a brand-new song name to carry the current conversation to that new song, so that saving my work under a new name does not reset the Chat tab.
2. As a composer, I want an active agent run to continue through a carried Save As, so that the agent can finish its current turn and reply after saving.
3. As a composer, I want carried Save As not to stop the run or show a “Run interrupted: song changed” entry, so that saving is not treated as a song change.
4. As a composer, I want carried Save As to keep the same omp session id, so that my next message resumes the same agent context.
5. As a composer, I want carried Save As to keep the session disabled state, so that turning resume off is not silently undone.
6. As a composer, I want carried Save As to keep my unsent prompt-input draft and any uncommitted session-id box draft, so that saving under a new name does not discard what I was editing.
7. As a composer, I want the Chat tab transcript to remain visible and unchanged after a carried Save As, so that the conversation looks continuous.
8. As a composer, I want the history sidecar to move from the old song name to the new name, so that reopening the new song restores the carried history and session state.
9. As a composer, I want the original song file to remain on disk under its old name, so that Save As still leaves my previous save intact.
10. As a composer, I want reopening the original song name after a carried Save As to start with a fresh conversation, so that the old file does not keep a duplicate claim on the moved session.
11. As a composer, I want Save As onto an existing song file to keep today’s stop-and-reset behavior, so that an existing song’s own chat history is never adopted into the live conversation.
12. As a composer, I want overwrite-existing Save As to bind a fresh, enabled, empty conversation, so that the overwritten song starts clean.
13. As a composer, I want overwrite-existing Save As to stop any active run, so that the agent cannot keep working against a reset conversation.
14. As a composer, I want the existing overwrite confirmation to remain unchanged, so that destructive overwrites are still explicit.
15. As a composer, I want Saving As onto the bound name to remain a plain save, so that ordinary saving keeps the conversation, draft, and active run untouched.
16. As a composer, I want the Save As branch to be chosen by whether the target song file already exists before the write, so that overwrite behavior is based on real song identity, not chat sidecar residue.
17. As a composer, I want a leftover target sidecar with no target song file to be treated as a brand-new target and replaced or removed by the carry, so that stale orphan history never resurrects as the new song’s conversation.
18. As a composer, I want a manual carried Save As from a song with no existing sidecar to create no sidecar of its own, so that the existing lazy-persistence rule is preserved.
19. As a composer, I want the next history write after such a carry to create the new song’s sidecar, so that history and session state persist on the normal schedule — for an API-origin carry, the carried Save As summary recording is that next write.
20. As a composer, I want a malformed source sidecar to stay preserved under the original song name and not be carried to the new one, so that corrupt bytes are never silently moved or discarded.
21. As a composer, I want Save As from a malformed source sidecar to bind the new song a fresh, enabled, empty conversation, so that the new song is usable and not blocked by the old corruption.
22. As a composer, I want a failed sidecar move during a carried Save As to leave the song saved and bound under the new name, so that a chat metadata failure does not undo the successful song save.
23. As a composer, I want a failed sidecar move to keep the carried conversation, session state, draft, and active run bound to the new song, so that chat continuity is not destroyed by the failure.
24. As a composer, I want a failed sidecar move to return an error that the API caller sees and the UI surfaces, so that the agent or user can respond to it.
25. As a composer, I want a failed sidecar move not to reset the session, not to add an automatic transcript error entry, and not to record an operation summary for the failed operation, so that the error is handled through normal reporting rather than hidden side effects.
26. As a composer, I want an agent-driven carried Save As summary to be recorded in the new song’s carried history and sidecar with the carried session state, so that the narrative follows the conversation.
27. As a composer, I want later operation summaries from the same carried run to be recorded with the new song, so that the whole turn stays attached to one conversation.
28. As a composer, I want overwrite-existing Save As to keep routing its operation summary to the pre-operation song, so that existing summary isolation is unchanged.
29. As a composer, I want a malformed-source Save As not to write the Save As operation summary over the preserved corrupt sidecar, so that the malformed bytes stay untouched.
30. As a composer, I want manual UI Save As and agent API Save As to follow the same carry or reset policy, so that the result does not depend on how Save As was triggered.
31. As a composer, I want existing plain save, rename, New, Delete, Clear chat, and session-toggle behavior to remain unchanged, so that this change stays limited to Save As.
32. As a composer, I want the `.bgmrat-chat` format to remain schema version 1 with the same optional session fields, so that existing songs and tools keep working.
33. As a composer, I want carried Save As not to copy the source conversation and session id into two song sidecars, so that two songs never share one omp session.
34. As a composer, I want the in-app Chat help and README to describe the new Save As behavior accurately, so that users know when a conversation is carried and when it resets.
35. As a developer, I want the behavior tested through the existing app operation seam with a temporary workspace, real sidecar files, and the scripted chat runner, so that the contract is pinned without live omp.
36. As a developer, I want old tests that use brand-new-target Save As as a fresh-chat fixture updated to the new contract, so that tests describe the new behavior rather than preserving the old reset.
37. As a composer, I want Save As from an untitled song with no bound source song to follow the existing reset path, so that there is no undefined carry source and the new song starts fresh.

## Implementation Decisions

- **Classify Save As by the target song file before writing.** A Save As onto the bound name (case-insensitive) remains a plain save. A Save As onto another name whose song file already exists is overwrite-existing. A Save As onto a name with no target song file is brand-new carry. The existing overwrite confirmation check remains unchanged. A stale sidecar at a target with no song file does not make the target existing. A Save As with no bound source song (an untitled, never-saved song) is not a carry: it follows the existing reset path for both brand-new and existing target names, binding fresh/enabled/empty with the carried marker false.
- **Carry is a binding move, not a history copy.** After the song file is written, carried Save As uses the existing sidecar move behavior — not rename-open’s conversation rebind — to move the source sidecar to the target name. It attempts the move and captures the result, then synchronously sets the saved filename, clears the dirty flag, and updates the chat binding name through a binding-only carry update; any captured move error is propagated after that. Transcript, history, session id, disabled flag, prompt-input draft, and uncommitted session-id box draft remain in place because nothing wipes or reloads them. No per-field carry logic is introduced.
- **Carried Save As does not stop the active run.** The carry binding update changes only the binding name, synchronously inside the operation, so the periodic binding guard does not mistake it for a changed document and stop the run. It adds no interruption entry. It does not use the rename-open conversation-keeping rebind, whose name change stops a run; rename keeps that stop behavior. Overwrite-existing still stops the run and resets, as today.
- **The original song file stays; the source sidecar moves.** The move leaves the original song file under its old name with no sidecar, so reopening it starts fresh. The target owns the moved transcript and session state.
- **Existing sidecar move behavior supplies the edge cases.** A stale target sidecar is replaced when the source sidecar exists and removed when the source has none. A source with no sidecar therefore produces no target sidecar during the Save As operation itself. For a manual Save As, nothing creates the target sidecar until the next history write; for an API-origin carry, the operation-summary recording after the successful Save As is that next history write and creates it. The move uses the existing sidecar-store move behavior (remove any target sidecar, then rename); subsequent history writes keep the existing atomic temporary-file-plus-rename persistence. No schema change and no new sidecar fields.
- **Malformed source falls through to the existing reset path.** If the source sidecar is malformed, carry is skipped: the corrupt source bytes stay preserved under the original name, the target sidecar is reset, and the target binds fresh, enabled, and empty without a malformed-sidecar block. No new malformed-specific fresh-binding mechanism is introduced.
- **Move failure keeps the carried state and reports the error.** The song write, dirty-flag clear, and carried binding update complete before a sidecar move error is propagated, using the same bind-before-error ordering as rename-open but not its stopping rebind helper. On failure the target song remains saved and bound, the conversation, session state, both drafts, and active run stay with it, and no fresh reset occurs. The error is returned to the API caller/agent and surfaced by the UI; it adds no automatic transcript error entry and no failed-operation summary. The source sidecar may remain on disk for the agent or user to resolve.
- **Summary routing uses one internal carried marker.** The Save As operation result carries an internal carried/not-carried distinction solely for operation-summary recording; it is not added to the public API response JSON. Carried Save As records its summary live in the target’s carried history and sidecar, and subsequent operation summaries in the same run record there as well. Non-carried Save As keeps routing its summary to the pre-operation song, and a malformed-source reset path writes no summary over the preserved corrupt source sidecar.
- **One shared policy for UI and API.** The shared operation layer applies the same Save As behavior to both entry points. Save As dialog interaction and API shapes do not otherwise change.
- **No change to adjacent chat or file operations.** Plain save, rename, New, Delete, Clear chat, session-id editing, disabled toggling, draft persistence rules, help text for those features, and runner argv behavior remain as they are.
- **Documentation follows the contract.** Update the README active-song-change text that says Save As stops the run, the README Save As chat section, and the in-app Chat help Save As entry to describe the brand-new-target carry (including that it does not stop the run) and the overwrite-existing reset cases.

## Testing Decisions

- **Test external behavior through existing seams.** Assert observable state after real operations: bound filename, Chat transcript/history, session id and disabled state, draft, active run state, operation summary output, real `.bgmrat-chat` files, and current UI help text. Do not assert private branch structure or implementation-only helpers.
- **Primary seam: the app operation seam.** Use a temporary workspace, real sidecar files, and the scripted fake chat runner, calling Save As through the shared operation layer with both manual and API origins. This is the seam used by the existing chat history file-operation tests, chat session lifecycle tests, and operation-summary tests.
- **Existing operation-layer tests** cover Save As naming/confirmation rules and plain-save classification; no new production seam is introduced.
- **No new UI dialog/key seam.** Save As dialogs are unchanged and UI/API share the operation layer. User-visible Chat behavior after Save As is asserted at the app seam, including rendered Chat state where relevant.
- **No runner argv or spawn-seam change.** The same session id or disabled state must simply continue to be selected by the existing send path.
- **Cases to cover:**
  - brand-new-target Save As carries transcript/history, session id, disabled flag, prompt-input draft, and uncommitted session-id box draft; clears the dirty flag; moves the source sidecar to target; reopening target restores carried history/session; reopening source starts fresh;
  - active run continues through the carry with no interruption entry, and the next send still uses the same session id or remains stateless when disabled;
  - Save As onto the bound name remains a plain save;
  - overwrite-existing Save As still stops an active run, resets the target sidecar, and binds fresh/enabled/empty with existing summary routing;
  - brand-new target with an orphan sidecar and no song file replaces/removes the orphan;
  - manual Save As from a source with no sidecar produces no target sidecar during Save As, and the next history write creates it; API-origin carry records its summary live and thereby creates the target sidecar;
  - malformed source sidecar stays preserved under the source, target binds fresh/enabled/empty, and sending works;
  - Save As from an untitled song with no bound source (brand-new target, including an orphan target sidecar) follows the reset path: target binds fresh/enabled/empty, orphan target sidecar is reset, no carry occurs;
  - sidecar-move failure keeps the song saved/bound (dirty cleared) and conversation/session/drafts/run intact, returns an error, adds no transcript error entry, resets nothing, and records no failed-operation summary;
  - carried Save As summary and later operation summaries land in the target sidecar with carried session fields; overwrite-existing summary behavior stays unchanged; malformed-source summary is not written;
  - carried Save As API JSON response shape is unchanged and contains no internal carried marker;
  - documentation/help assertions updated for the new Save As semantics.
- **Update invalidated tests rather than re-pinning the old behavior.** Existing tests that treat brand-new-target Save As as a reset/fresh-chat fixture must move to the new contract; tests for overwrite-existing reset remain valid.

## Out of Scope

- Changing overwrite-existing Save As behavior or its overwrite confirmation.
- Copying the conversation/session into the original song’s sidecar or keeping a duplicate session id under the old song name.
- Changing plain save, rename, New, Delete, Clear chat, session-id editing, disabled toggling, or draft persistence.
- Moving, deleting, or rewriting the original song file during Save As.
- Automatic recovery from a failed sidecar move, duplicate-resolution policy, or retrying the move behind the user/agent’s back.
- New UI confirmations, warnings, toasts, or transcript error entries for Save As; changing Save As dialog behavior.
- Changing sidecar schema/version or adding fields; changing runner argv, addendum, API wire format, summaries for unrelated operations, or live omp testing.
- Fixing malformed-sidecar handling outside Save As; rename and other operations keep their current malformed behavior.
- Changing the save-first gate for unsaved songs.

## Further Notes

- Within the brand-new-target Save As branch only, this spec supersedes the earlier Chat spec’s rules that Save As starts a fresh empty history and that Save As of the bound song stops the run and rebinds, and the Chat Session Resume spec’s rules that Save As resets the target session state to a fresh UUID and routes the Save As summary to the previous song. For overwrite-existing Save As, Open, New, and the rest of those specs, the earlier clauses remain in force; the earlier specs remain the record of why the fresh-session rule existed.
- The implementation should stay small: classification into plain save / overwrite-reset / brand-new carry, one carry-binding update that does not stop the run, reuse of the existing sidecar move behavior, and one internal carried marker for summary routing. Cases such as carried state, orphan target sidecars, missing source sidecars, and move-failure ordering are consequences of those choices rather than separate mechanisms.
- A failed sidecar move leaves the source sidecar potentially present under the old name while the live conversation remains bound to the new name. The error is surfaced so the agent or user can resolve it; the app does not silently choose a destructive cleanup.
