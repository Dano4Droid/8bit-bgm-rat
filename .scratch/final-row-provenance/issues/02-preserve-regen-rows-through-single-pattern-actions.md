# 02: Preserve regen rows through single-pattern actions

**What to build:** Single-pattern generation no longer discards a whole-song pattern's bass and drum row provenance. New **Generate pattern** results record `basic` for both lanes; **Regenerate**, **Regenerate same seed** and **Rebuild accompaniment** read the pattern's stored choices and carry them into the new origin. A regenerated pattern stored on `Final` actually reads the final row, while a pattern stored on `Basic` stays basic even if its parameter snapshot's start bars would otherwise imply final. Patterns with no origin regenerate and rebuild as `basic` and gain an origin recording that.

**Blocked by:** 01 (Generator final-row settings and whole-song provenance).

**Status:** done

- [x] The accompaniment generator takes explicit bass and drum row choices instead of deriving them from fixed bar arithmetic, and one-bar generation passes the choices through that same seam.
- [x] New single-pattern generation records `basic` for both rows and ignores the two whole-song start settings.
- [x] Regenerate, Regenerate same seed and Rebuild accompaniment use the pattern's stored bass and drum choices and preserve them on the new origin.
- [x] Rebuild continues to preserve melody and follow the existing sub/reverb behaviour while re-rolling bass and drums according to the stored choices.
- [x] A pattern with no origin regenerates and rebuilds as `basic`, and its new origin records `basic`/`basic`.
- [x] A stored `Final` choice reads the final row during regeneration; a stored `Basic` stays basic even when the parameter snapshot's final start bars are `1`.
- [x] Generator and one-bar tests cover new-pattern defaults, stored-choice preservation for both lanes, no-origin fallback, rebuild behaviour, and the anti-drift case where stored basic disagrees with parameters.
- [x] README and Help explain that one-bar actions use the pattern's stored regen rows, not the whole-song start settings.
- [x] Quality gate passes from the project's configured shell.
