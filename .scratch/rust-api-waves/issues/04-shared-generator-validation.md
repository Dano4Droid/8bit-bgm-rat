# 04: Prefactor — shared generator-validation module

**What to build:** The generator range rules live in one shared module referenced by both the existing generation paths and the coming partial-update operation, so the rules cannot drift between them — a behaviour-preserving move that makes the next ticket safe and small.

**Blocked by:** 03 (Whole-mask chord entry edit (`set_chord_entry_mask`) and cookbook update)

**Status:** ready-for-agent

- [ ] The generator range rules and timing-value rules move verbatim (same checks, same error messages) into a new shared generator-validation module in the operations layer
- [ ] All existing generation call sites reference the shared module; no caller behaviour changes (same accept/reject outcomes, same wording, same snapshot/dirty behaviour)
- [ ] No operation, payload, result, reference, or format changes in this ticket; the library-id existence check is **not** added yet (it lands with ticket 05 on the update path only)
- [ ] Full existing test suite passes unchanged (`cargo test`, `cargo fmt --check`) — any test that pins validation wording passes without modification
