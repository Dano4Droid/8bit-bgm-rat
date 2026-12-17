# 05: Partial generator update (`update_generator`) and skill patch

**What to build:** An agent can change one generator field (tempo, progression, density…) by naming just that field, instead of fetching the whole generator block and resending it — with the whole request validated before anything is applied.

**Blocked by:** 04 (Prefactor — shared generator-validation module)

**Status:** ready-for-agent

- [ ] Absent field = unchanged for every field; result is exactly `{generator: <full resulting block>, changed, summary}` with the block nested under the `generator` key and `summary` meaningful only when `changed`
- [ ] `preset` is triple-state: absent keeps, `null` clears, value sets and must exist in the library; null on any non-preset field means unchanged; present non-preset fields do **not** auto-clear `preset`
- [ ] Field rules: `seed` any u64; `bars` 1–256 (checked on the update path against the merged generator block, since the shared range rules carry neither `bars` nor `seed`); `speed` one of the 8 song speeds; `meter` a whole `{num, den}` object in the allowed set (partial meter rejected); `step` one of the allowed denominators; `chord`/`bass`/`drums`/`melo_tone`/`sub_tone` must exist in the library (existence check owned by the shared validation module, update path only); `bass_quantize` 12–15; final bars 0–256; `melo_lowest_note` 28–33; `melo_density` one of 0/2/4; `transpose` −5–6; `layout` a whole object with only the 6 legal combos; booleans must be booleans
- [ ] Validate-before-mutate: any field error rejects the whole call, applies nothing, and names the offending field; range checks reuse the shared validation module from ticket 04
- [ ] Empty `{}` and all-identical payloads return `changed: false` with the full block, no snapshot, no dirty; an actual change takes exactly one snapshot (one undo restores the prior block) and marks dirty, via the clone → set → compare → swap shape beside the preset/tone updates
- [ ] Fresh-mode only, no GUI variant or session path; generated operation reference gains the op; CLI passthrough unchanged
- [ ] Skill gains a short partial-update note (name only the fields to change; `preset` triple-state; all-or-nothing validation)
- [ ] Tests: partial update changes only present fields with one undo step; `{}`/identical no-ops; mid-payload error applies nothing; preset triple-state incl. no-auto-clear; unknown library ids rejected naming the field; whole-object `meter`/`layout`; each numeric/list range enforced naming the field; result shape; reference inventory includes the op
- [ ] `cargo test` and `cargo fmt --check` pass
