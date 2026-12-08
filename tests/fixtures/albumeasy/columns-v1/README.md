# Fixture Family: `columns-v1` (Page-Level Columns — `PAGE_COLUMN_START` / `NEXT` / `STOP`)

## For Stamp Collectors (Easy Overview)

Sometimes an album page looks much better when two sections sit **side by side** — for example:

- Placing a **tall strip or souvenir sheet** in the left column next to **two or three rows of smaller stamps** in the right column.
- Placing a **group of classic stamps** on the left beside a **shaded historical commentary box** on the right.
- Running existing **AlbumEasy `.txt` albums** that use `PAGE_COLUMN_START`, `PAGE_COLUMN_NEXT`, and `PAGE_COLUMN_STOP` directly in StampAlbumGen2's Native PDF engine without rewriting a single line.

> **When to use which command?**
> - For **pure text in 2 or 3 columns** (like a Wikipedia country history page), use the single unified `NATIVE_TEXT_BLOCK_START (columns=2 ...)` command (see [`text-block-v1`](../text-block-v1/README.md)).
> - For **stamps side-by-side with other stamps or text**, or for **AlbumEasy `.txt` compatibility**, use `PAGE_COLUMN_START` / `PAGE_COLUMN_NEXT` / `PAGE_COLUMN_STOP` (or the native aliases `NATIVE_PAGE_COLUMN_START` / `NEXT` / `STOP`).

---

## Variations & Rendered Visual Proofs

All fixtures use the standard **US Letter (`215.9 × 279.4 mm`)** page size.

| Source Fixture | Rendered Native PDF | What It Demonstrates |
| --- | --- | --- |
| [`equal-text-columns.stampalbum`](equal-text-columns.stampalbum) | [`equal-text-columns-native.pdf`](equal-text-columns-native.pdf) | Equal 50/50 text columns (`50.0 5.0 2.5 2.5 5.0`), per-column `COLOUR_PAGE_TEXT`, multi-paragraph right column, and clean full-width resumption after `PAGE_COLUMN_STOP`. |
| [`asymmetric-60-40-columns.stampalbum`](asymmetric-60-40-columns.stampalbum) | [`asymmetric-60-40-columns-native.pdf`](asymmetric-60-40-columns-native.pdf) | 5-arg asymmetric 60/40 split, legacy AlbumEasy 4.2.1 1-arg gap shorthand (`PAGE_COLUMN_START (3.5)`), and 0-arg default (`PAGE_COLUMN_START`). |
| [`mixed-stamps-and-text.stampalbum`](mixed-stamps-and-text.stampalbum) | [`mixed-stamps-and-text-native.pdf`](mixed-stamps-and-text-native.pdf) | Mixed stamp+text columns matching `docs/easy/Columns.txt`: 50/50 tall strip beside 3 stacked rows, and 70/30 `ROW_ALIGN_MIDDLE` showcase with multi-line `STAMP_HEADING`s. |
| [`native-column-aliases-and-blocks.stampalbum`](native-column-aliases-and-blocks.stampalbum) | [`native-column-aliases-and-blocks-native.pdf`](native-column-aliases-and-blocks-native.pdf) | `NATIVE_PAGE_COLUMN_START/NEXT/STOP` pairing a 42% stamp showcase column with a 58% shaded Markdown `NATIVE_TEXT_BLOCK_START` callout box. |
| [`all-in-one-compare.stampalbum`](all-in-one-compare.stampalbum) | [`all-in-one-compare-native.pdf`](all-in-one-compare-native.pdf) | **All 4 variations** combined on 4 consecutive US Letter pages with automatic `$PAGES$` footer numbering. |

---

## Technical Reference

### Supported Commands & Aliases

- `PAGE_COLUMN_START` / `NATIVE_PAGE_COLUMN_START`
- `PAGE_COLUMN_NEXT` / `NATIVE_PAGE_COLUMN_NEXT`
- `PAGE_COLUMN_STOP` / `NATIVE_PAGE_COLUMN_STOP`

### Parameter Grammar (`PAGE_COLUMN_START`)

```text
PAGE_COLUMN_START                                                  # 50% / 50%, 0 mm padding
PAGE_COLUMN_START (gap_mm)                                         # 4.2.1 shorthand when gap_mm <= 10.0: 50/50 with gap_mm on each side of split
PAGE_COLUMN_START (left_pct)                                       # 4.5.0 shorthand when left_pct > 10.0: left_pct / (100 - left_pct), 0 mm padding
PAGE_COLUMN_START (left_pct outer_l)                               # symmetric outer padding
PAGE_COLUMN_START (left_pct outer_l inner_l)                       # symmetric outer + symmetric inner gutter
PAGE_COLUMN_START (left_pct outer_l inner_l inner_r)               # symmetric outer + asymmetric inner gutter
PAGE_COLUMN_START (left_pct outer_l inner_l inner_r outer_r)       # full AlbumEasy 4.5.0 5-argument form
```

### Region-Scoping Geometry

Given active page `content_bounds` of width `W = right - left` and split coordinate `split_x = left + W * (left_pct / 100.0)`:

- **Left column bounds**: `[left + outer_l, split_x - inner_l]`
- **Right column bounds**: `[split_x + inner_r, right - outer_r]`
- **`PAGE_COLUMN_START`**: Flushes any open stamp row, saves `start_y = top`, and activates the left column bounds.
- **`PAGE_COLUMN_NEXT`**: Flushes any open left-column row, records `left_bottom_y = top`, resets `top = start_y`, and activates the right column bounds.
- **`PAGE_COLUMN_STOP`**: Flushes any open row, restores full `content_bounds`, and sets `top = min(left_bottom_y, right_bottom_y)` (the lowest cursor of either column).
- **`PAGE_START` / page break**: Automatically closes any open column section after flushing pending rows (matching AlbumEasy semantics).
- **Scoped commands**: `PAGE_TEXT*`, `PAGE_TEXT_PARAGRAPH_START`, `NATIVE_TEXT_BLOCK_START`, `PAGE_RULE_H`, `PAGE_VSPACE`, `ROW_START_*`, `STAMP_ADD*`, and `STAMP_HEADING` all automatically measure and align inside the active column bounds while leaving `page.layout.content_bounds` intact for page borders, headers, and footers.

### Validation Rules

- `left_pct` must be strictly between `5.0` and `95.0`; all padding values must be finite and non-negative; both columns must retain `> 2.0 mm` usable width.
- Nested `PAGE_COLUMN_START`, calling `PAGE_COLUMN_NEXT` without `PAGE_COLUMN_START` (or twice in the same section), and calling `PAGE_COLUMN_STOP` without `PAGE_COLUMN_START` all return clear line-numbered validation errors.

### Reference Provenance

- AlbumEasy 4.5.0 sample: [`docs/easy/Columns.txt`](../../../../docs/easy/Columns.txt) (verified to render verbatim in `tests/native_pdf_columns.rs`).
- Planning doc: [`docs/future_plans/NATIVE_TEXT_BLOCK_PLAN.md`](../../../../docs/future_plans/NATIVE_TEXT_BLOCK_PLAN.md) (§2.2 & Phase 1B).
