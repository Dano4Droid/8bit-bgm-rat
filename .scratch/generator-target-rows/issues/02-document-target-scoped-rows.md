# 02: Document target-scoped Generator rows and actions

**What to build:** The help overlay and README describe the shipped contract: each Generator target shows its own field rows and its own action rows, and the two lists differ by target. The Generator help topic and the README's Generator section give both row lists and both action lists and state that the sets differ by target, so a shorter form is not mistaken for a bug. The Song page help and README name every entry point for the two forms — `g` for the song form, a Library preset's `Apply` for the song form, and the pool's `Generate` button for the pattern form. Both note that a preset also writes song-level values the pattern form does not use. The help render tests and their rendered-line count pin move with the new text.

**Blocked by:** 01 (Scope the Generator form to its target).

**Status:** done

- [x] The Generator help topic lists the song form's field rows and its single action, and the pattern form's field rows and its two actions, and states that the sets differ by target.
- [x] The README's Generator section gives the same two row sets and two action sets, including that the song form hides `pattern chord`/`pattern entry` and the pattern form hides `bars`, `share identical`, `bass final bar`, `drums final bar` and `chord progression`.
- [x] The Song page help and README name `g`, a Library preset's `Apply`, and the pool's `Generate` button as the entry points for their forms.
- [x] The Generator help and README note that a preset also sets song-level values the pattern form does not use.
- [x] No help or README text still claims all three actions appear in both forms, or lists a hidden row as part of a form that no longer shows it.
- [x] Help render tests and the rendered non-empty-line count pin reflect the new text; no test is re-pinned to preserve the old wording.
- [x] Quality gate passes from the project's configured shell.
