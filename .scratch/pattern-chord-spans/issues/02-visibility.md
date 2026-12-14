# 02: Chord-span visibility in the tracker header and pool

**What to build:** A pattern's mid-bar chord spans become visible without opening Pattern Info. The tracker header keeps the first span's root and appends the extra span locations, capped at three plus an ellipsis. The Song page's pool table gains a `spans` column after `progression` showing `-` for empty, `1` for one span and the count otherwise. The pool must actually render that column at the supported minimum 100×30 terminal, which requires the shared table header line to truncate headers to their column width exactly as data cells already do. Pattern Info stays unchanged and remains the detailed view.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] The tracker header shows `chord -` for empty spans, `chord <root>` with no suffix for one span, and `chord <root> +[a,b,c]` for extra locations; the suffix keeps the first three extra locations and adds `,…` only when there are more than three (three extras render without an ellipsis).
- [ ] The Song pool table gains a seventh `spans` column after `progression` whose derived values are `-` for empty, `1` for one span and the numeric count otherwise.
- [ ] The pool column width budget is honored: full widths 6/20/5/16/5/24/6 for label/name/uses/layout/chord/progression/spans; when the inner width is below 82 the deficit is taken from progression (floor 6), then name (8), then layout (9), then label (3), never from uses, chord or spans; the arithmetic holds at width 46 and across 42–45.
- [ ] The shared table header line truncates each header to its column width exactly as data rows clip cells, and this change leaves other tables' headers unaffected.
- [ ] At a 100×30 render the pool's `spans` header and a sample span value are visible in the rendered buffer (not only that the derived rows contain seven cells), and the `progression` header is the 6-wide `progre`.
- [ ] A direct table test shows a header longer than its column is truncated to the column width.
- [ ] Direct pool-row derivation tests cover the seventh column's three value forms, and Pattern Info's span output is unchanged.
- [ ] The quality gate passes.
