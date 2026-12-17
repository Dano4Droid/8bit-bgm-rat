# 03: Whole-mask chord entry edit (`set_chord_entry_mask`) and cookbook update

**What to build:** An agent can replace a library chord entry's entire mask in one call — atomically, with one undo snapshot — instead of issuing 4–7 per-cell edits; the skill cookbook then teaches the whole-mask call as the primary recipe.

**Blocked by:** 02 (Generation warnings on generate/regenerate results)

**Status:** ready-for-agent

- [ ] Payload is `{"id": <progression-id>, "index": <entry-index>, "notes": "<12-digit mask>"}`; result is `{changed, summary}` with the summary naming the entry
- [ ] A malformed mask (not exactly 12 cells, or a digit outside 0/1/2/3/9) is rejected at parse as `validation_failed` before the lock check (span-operation precedent) — pinned exception to the order below
- [ ] Otherwise refusal order mirrors the per-cell role operation: locked-pool refusal first (all chord edits refused while the pattern pool is non-empty), then unknown id / out-of-range index, then repeat-entry refusal, then library validation; every refusal changes nothing
- [ ] Library validation requires at least one required/tone cell; there is explicitly no root-required rule and multi-root masks are legal and applied as given
- [ ] Repeat entries (no mask) are refused with the role operation's existing "entry has no notes mask" message
- [ ] Base policy: payload carries no base; if the entry has an explicit base the new mask cannot fit, reject with `validation_failed` and change nothing — never silently clear or rewrite the base
- [ ] Identical mask returns `changed: false` with no undo snapshot and no dirty marking; an actual change takes exactly one snapshot (one undo restores the prior mask) and marks dirty
- [ ] Fresh-mode only, no GUI variant; generated operation reference gains the op with payload/result documented; CLI passthrough unchanged
- [ ] Skill cookbook: whole-mask call becomes the primary recipe (one call per entry, locked-pool/base-fit/repeat refusals stated); per-cell diff workflow demoted to fallback; no root-required claim anywhere
- [ ] Tests: applied with one snapshot + dirty + undo-restores; identical no-op; repeat refused; base mismatch refused unchanged; locked pool refuses first; malformed mask (`validation_failed`, incl. locked-pool case); no-required/tone rejected; multi-root accepted; result shape on changed and identical calls; reference inventory includes the op
- [ ] `cargo test` and `cargo fmt --check` pass
