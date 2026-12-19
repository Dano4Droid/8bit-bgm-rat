# 01: Neutral workspace file-name validation

**What to build:** Extract the workspace file-name safety rules into a neutral shared helper that accepts a resource label, and use it for SFX documents so SFX storage does not import music UI validation code or leak song wording. Existing song and template naming behavior and messages stay unchanged.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] A shared storage/domain validator accepts the `(name, resource_label)` pair and enforces the existing rules: non-empty, no leading/trailing whitespace, no traversal components, no path separators, no trailing dot, length cap, Windows-forbidden characters, and reserved device names.
- [ ] Existing song and template name validation keeps identical accept/reject behavior and error messages, covered by tests.
- [ ] SFX validation uses the same rules with SFX-specific wording (for example `sfx name ...`), covered by tests.
- [ ] SFX domain/storage code has no import of music UI operation validation.
- [ ] Affected modules' formatter and tests are green.
