# Planning Document: Native PDF Rich Text Blocks, Columns & Review UI Authoring

**Status:** In Progress — Phases 1A (#191), 1B (#192), 2 (#193) & 3 (#194) Implemented; Phase 4 Pending Visual Sign-Off  
**Target Version:** Post-v1.16.3 (`STAMPALBUM 1` extension)  
**Related Trackers:** [`ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md`](../guides/ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md), [`NATIVE_PDF_COMMAND_CHECKLIST.md`](../guides/NATIVE_PDF_COMMAND_CHECKLIST.md)

---

## 1. Collector-Friendly Overview

Stamp albums are more than grids of stamp boxes — collectors often want rich historical context alongside their stamps:

- **Country Introduction & Postal History pages** (for example, an edited Wikipedia or Grokipedia postal history article placed right after the cover page, optionally laid out in clean 2-column magazine/reference style).
- **Era & Section Divider pages** (e.g., _"Classic Imperforate Issues (1840–1879)"_ or _"Airmail & Special Delivery"_).
- **Detailed Series Notes** placed neatly **above** or **below** a stamp series to explain engravers, printings, watermarks, or historical significance.
- **Appendix / Collector Notes pages** at the end of an album (bibliography, watermark key, bilingual notes side-by-side, exhibition notes).

Today, StampAlbumGen2 only supports basic `PAGE_TEXT` and plain `PAGE_TEXT_PARAGRAPH_START/END` (which has no bold/italic/headings/lists, no multi-column flow, falls back to left alignment instead of true justification, fails if a paragraph overflows the bottom of a page, and has no Review UI editor).

**Native Text Blocks** solve both halves of the problem:

1. **One Unified Native PDF Command**: A single `NATIVE_TEXT_BLOCK_START (...)` / `NATIVE_TEXT_BLOCK_END` command combines **all text styling, Markdown formatting, callout box options, and multi-column configuration** in one place — with **true justified alignment**, optional **bordered/shaded callout boxes**, optional **2- or 3-column layouts** (balanced, sequential, or manual split), and **automatic multi-page overflow**.
2. **Easy Review UI Authoring**: A dedicated **Text Blocks** manager dialog in Review UI — complete with a formatting toolbar, column/box style controls, **Import from Wikipedia** button, live preview, placement selector, and a quick **Add Series Note** shortcut — stored safely in the country's SQLite database.

---

## 2. Unified Native Command Grammar & AlbumEasy Compatibility

### 2.1 Single Unified `STAMPALBUM 1` Command: `NATIVE_TEXT_BLOCK_START` / `NATIVE_TEXT_BLOCK_END`

All text typography, spacing, callout-box framing, **and column settings** live inside one clean `NATIVE_TEXT_BLOCK_START (...)` header:

```text
NATIVE_TEXT_BLOCK_START (font=TN size=11 align=JUSTIFIED color=black pad_l=6.0 pad_r=6.0 vspace=4.0 format=markdown columns=2 column_gap=6.0 column_flow=balanced column_rule=0.15 column_rule_color=lightgrey title_span=true)
# Postal History of Switzerland

Before 1849, each Swiss canton issued its own stamps. The earliest issues—**Zürich 4 & 6 Rappen** (1843), *Double Geneva* (1843), and the **Basel Dove** (1845)—are among the world's great philatelic classics.

---

## Key Milestones
- **1843**: First cantonal stamps issued in Zürich and Geneva.
- **1849**: Federal postal administration established (`Post- und Telegraphenverwaltung`).
- **1850**: First federal issues (*Orts-Post*, *Poste Locale*, and *Rayon* series).

> Collector note: Early Rayon issues exist both with and without framed crosses.
NATIVE_TEXT_BLOCK_END
```

For explicit side-by-side manual columns (e.g., bilingual notes, or a 60%/40% split where Column 1 is history and Column 2 is a technical specification list), set `column_flow=manual` and place `:::column` on its own line inside the block:

```text
NATIVE_TEXT_BLOCK_START (font=TN size=10 align=JUSTIFIED columns=60:40 column_gap=6.0 column_flow=manual box_border=0.25 box_fill=#F8FAFC box_pad=4.0)
## Historical Context
Issued on 1 January 1850 following unification of the Swiss federal postal system...
:::column
## Technical Details
- **Printer:** Lithography, Durheim (Bern)
- **Paper:** Wove, unwatermarked
- **Perforation:** Imperforate
NATIVE_TEXT_BLOCK_END
```

#### Complete Unified Header Parameters (`key=value`, all optional with sensible defaults)

| Group           | Parameter           | Default       | Accepted Values                                                     | Meaning                                                                                                                                                                   |
| --------------- | ------------------- | ------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Typography**  | `font`              | `TN`          | `HN`, `TN`, `CN` (or any built-in font token)                       | Base font family; Markdown bold/italic automatically selects matching weight/style (`TN`→`TB`/`TI`/`TS`, `HN`→`HB`/`HI`/`HS`, `CN`→`CB`/`CI`/`CS`).                       |
|                 | `size`              | `11.0`        | Positive `f64` (pt)                                                 | Base body font size; headings scale proportionally (`#` 1.45×, `##` 1.25×, `###` 1.10×).                                                                                  |
|                 | `align`             | `LEFT`        | `LEFT`, `CENTER` (`CENTRE`), `RIGHT`, `JUSTIFIED`                   | Paragraph horizontal alignment (true inter-word justification supported).                                                                                                 |
|                 | `color`             | `black`       | Any `native_pdf::colour::Color` (named, `#RGB`, `#RRGGBB`, `rgb()`) | Primary text ink color (also accepts `colour=`).                                                                                                                          |
|                 | `line_spacing`      | `1.25`        | `1.0`–`2.5`                                                         | Line-height multiplier.                                                                                                                                                   |
|                 | `format`            | `markdown`    | `markdown`, `plain`                                                 | Enables practical Markdown parsing or preserves literal plain text.                                                                                                       |
| **Spacing**     | `pad_l` / `pad_r`   | `0.0` / `0.0` | Non-negative `f64` (mm)                                             | Left and right inset from active content bounds.                                                                                                                          |
|                 | `vspace`            | `4.0`         | Non-negative `f64` (mm)                                             | Trailing vertical space after the block.                                                                                                                                  |
| **Columns**     | `columns`           | `1`           | `1`, `2`, `3`, or custom ratio list like `60:40` or `30:40:30`      | Equal columns (`2` = 50/50, `3` = 33/33/33) or explicit percentage widths summing to 100.                                                                                 |
|                 | `column_gap`        | `6.0`         | Non-negative `f64` (mm)                                             | Horizontal gutter between adjacent columns.                                                                                                                               |
|                 | `column_flow`       | `balanced`    | `balanced`, `sequential`, `manual`                                  | `balanced`: equalizes column heights on final page; `sequential`: fills col 1 to page bottom then flows to col 2; `manual`: advances columns only at `:::column` markers. |
|                 | `column_rule`       | `0.0`         | Non-negative `f64` (mm)                                             | Optional vertical divider line thickness drawn centered in the gutter (`0` = none).                                                                                       |
|                 | `column_rule_color` | `lightgrey`   | Any `Color`                                                         | Stroke color for vertical column rule (also accepts `column_rule_colour=`).                                                                                               |
|                 | `title_span`        | `false`       | `true`, `false`                                                     | When `true` and the block begins with a `# H1` heading, spans that title across the full block width before splitting into columns below.                                 |
| **Callout Box** | `box_border`        | `0.0`         | Non-negative `f64` (mm)                                             | Optional outer frame thickness (`0` = no frame).                                                                                                                          |
|                 | `box_border_color`  | `grey`        | Any `Color`                                                         | Outer frame stroke color (also accepts `box_border_colour=`).                                                                                                             |
|                 | `box_fill`          | `none`        | `none` or any `Color` (e.g., `#F7F9FC`)                             | Optional shaded callout background fill.                                                                                                                                  |
|                 | `box_pad`           | `4.0`         | Non-negative `f64` (mm)                                             | Inner padding when `box_border > 0` or `box_fill != none`.                                                                                                                |
| **Pagination**  | `keep_together`     | `false`       | `true`, `false`                                                     | When `true`, starts a fresh page rather than splitting a short block/callout across pages.                                                                                |

> **Escaping:** Prefix any literal body line starting with `NATIVE_TEXT_BLOCK_END` or `:::column` with `\` to keep it as literal text.

---

### 2.2 How AlbumEasy `PAGE_COLUMN_START` / `PAGE_COLUMN_NEXT` / `PAGE_COLUMN_STOP` Fit In

AlbumEasy 4.5.0 has **page-level column commands** (`PAGE_COLUMN_START`, `PAGE_COLUMN_NEXT`, `PAGE_COLUMN_STOP` — see [`docs/easy/Columns.txt`](../easy/Columns.txt)) that can wrap **either** paragraphs **or** stamp rows side-by-side (e.g., a tall stamp in the left column beside two rows of smaller stamps in the right column).

To give collectors **one unified command for Native PDF text** _and_ **full compatibility with existing AlbumEasy `.txt` scripts**, the design cleanly separates the two concerns while sharing the same layout bounds:

1. **In Native `.stampalbum` & Review UI (One Unified Command):**
   - Collectors use `NATIVE_TEXT_BLOCK_START (columns=2 ...)` for all single-column and multi-column text blocks — no extra wrapper commands needed!
2. **In AlbumEasy `.txt` Compatibility Mode (`src/native_pdf/albumeasy.rs`):**
   - Implement `PAGE_COLUMN_START (left_pct [pad_outer_l [pad_inner_l [pad_inner_r [pad_outer_r]]]])`, `PAGE_COLUMN_NEXT`, and `PAGE_COLUMN_STOP` as a **horizontal region-scoping state** on the active page:
     - `PAGE_COLUMN_START` saves the current vertical cursor `column_start_y = top` and full `page_bounds`, then narrows active horizontal bounds to the left column (`left_pct%` of width minus padding).
     - `PAGE_COLUMN_NEXT` records `left_col_bottom = top`, resets `top = column_start_y`, and switches active horizontal bounds to the right column.
     - `PAGE_COLUMN_STOP` restores full-width `page_bounds` and sets `top = min(left_col_bottom, right_col_bottom)` (lowest cursor of either column).
   - Because `PAGE_TEXT*`, `PAGE_TEXT_PARAGRAPH_START`, `PAGE_RULE_H`, `ROW_START_*`, `STAMP_ADD*`, **and** `NATIVE_TEXT_BLOCK_START` all measure against the active horizontal bounds, `PAGE_COLUMN_START/NEXT/STOP` automatically supports **both** text-only AlbumEasy columns (page 1 of `Columns.txt`) and mixed stamp+text AlbumEasy columns (page 2 of `Columns.txt`) with one small, self-contained state machine!
   - _(Optional native aliases `NATIVE_PAGE_COLUMN_START` / `NATIVE_PAGE_COLUMN_NEXT` / `NATIVE_PAGE_COLUMN_STOP` can be added in Phase 1B specifically for mixed stamp+text side-by-side page layouts, while keeping text-only multi-column layouts inside the unified `NATIVE_TEXT_BLOCK_START` command.)_
3. **Other Legacy AlbumEasy Upgrades Included in Phase 1:**
   - Wire `COLOUR_PAGE_TEXT` / `COLOR_PAGE_TEXT` in `albumeasy.rs`.
   - Upgrade `PAGE_TEXT_PARAGRAPH_START` to use the same **true `JUSTIFIED` alignment** and **automatic multi-page continuation** instead of left-fallback / bottom-overflow hard errors.

### 2.3 Graceful Fallback in Legacy AlbumEasy `.txt` Export

When generating `.txt` alongside `.stampalbum`, StampAlbumGen2 preserves 100% AlbumEasy 4.5.0 compatibility:

| Native Text Block Feature                                         | Legacy AlbumEasy `.txt` Projection                                                                                                                           |
| ----------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Single-column `#`/`##`/`###` headings                             | `PAGE_TEXT (HB <scaled_size> "<heading text>" 3.0)`                                                                                                          |
| Single-column body paragraphs (Markdown markers stripped cleanly) | `PAGE_TEXT_PARAGRAPH_START (<font> <size> <align> <pad_l> <vspace> <pad_r>)` ... `PAGE_TEXT_PARAGRAPH_END`                                                   |
| 2-column Text Block (`columns=2` or `columns=60:40`)              | `PAGE_COLUMN_START (<left_pct> <pad_l> <half_gap> <half_gap> <pad_r>)` + Column 1 paragraphs + `PAGE_COLUMN_NEXT` + Column 2 paragraphs + `PAGE_COLUMN_STOP` |
| 3-column Text Block (`columns=3`)                                 | Falls back to single-column paragraphs + `# NATIVE-ONLY: 3-column layout projected to single column in .txt`                                                 |
| Bullet / numbered lists                                           | Indented paragraph lines prefixed with `- ` or `1. `                                                                                                         |
| Blockquote (`> ...`)                                              | Indented italic paragraph (`TI`/`HI`, extra `+6 mm` left pad)                                                                                                |
| Horizontal rule (`---`)                                           | `PAGE_RULE_H (0.25 4.0)`                                                                                                                                     |
| Callout box border / fill / column rule                           | Emitted as paragraphs + `# NATIVE-ONLY: box border/fill/column_rule omitted in .txt`                                                                         |

---

## 3. Practical Markdown Subset & Typography Engine

### 3.1 Supported Markdown Constructs

Built with a lightweight, panic-free Rust parser (zero `.unwrap()`):

- **Block elements:**
  - ATX headings: `#` (H1), `##` (H2), `###` (H3)
  - Paragraphs separated by blank lines
  - Unordered lists (`- `, `* `) with hanging bullet indent
  - Ordered lists (`1. `, `2. `) with aligned number gutter
  - Blockquotes (`> `) with vertical accent bar (0.5 mm) and left indent
  - Thematic horizontal rules (`---` or `***`)
  - Manual column break (`:::column`) when `column_flow=manual`
- **Inline spans (composable within any line):**
  - `**bold**` → Bold family (`HB` / `TB` / `CB`)
  - `*italic*` → Italic/Oblique family (`HI` / `TI` / `CI`)
  - `***bold italic***` → Bold-Italic family (`HS` / `TS` / `CS`)
  - `` `monospace` `` → Courier (`CN`)
  - Escaped punctuation (`\*`, `\#`, `\\`)
  - WinAnsi / typography sanitization (smart quotes, dashes, European diacritics)

### 3.2 Span-Aware Wrapping, True Justification, Multi-Column & Pagination

- **Span-aware word wrapping**: Each paragraph tokenizes into styled word runs (`StyledToken { text, font, size_pt, color, width_mm }`), measured with exact AFM font metrics via `oxidize_pdf::text::measure_text` and wrapped greedily to the active column width `col_w`.
- **True justification (`JUSTIFIED`)**: Non-final wrapped lines containing ≥ 2 tokens and filling ≥ 55% of `col_w` distribute `(col_w - line_width) / gap_count` evenly between words. Final lines of paragraphs and headings stay naturally spaced.
- **Multi-column layout inside `NATIVE_TEXT_BLOCK_START`**:
  - Compute column rectangles `[col_0, col_1, ...]` inside `[inner_left .. inner_right]` using `columns` ratios and `column_gap`.
  - If `title_span=true` and the first block is an H1 heading, render it full-width across `[inner_left .. inner_right]` and start columns directly underneath.
  - **`sequential` flow**: Fill column 0 down to `content_bounds.bottom`, then column 1, then advance to a continuation page and repeat.
  - **`balanced` flow**: When remaining lines fit on the current page across the available columns, binary-search the minimum vertical column height `H` (respecting heading orphan protection) so all columns end evenly at nearly identical bottoms. If content exceeds one full page, fill full pages sequentially and balance only the final page!
  - **`manual` flow**: Advance from column `i` to `i + 1` at `:::column` markers.
  - Optional vertical `column_rule` line is drawn down the center of each gutter spanning the tallest rendered column on that page.
- **Automatic multi-page flow & orphan protection**:
  - Headings (`#`/`##`/`###`) never strand alone at the bottom of a column or page (keep heading + ≥ 2 lines of the following block together).
  - Tall callout boxes split cleanly across page breaks (open bottom edge on page N, open top edge on page N+1) unless `keep_together=true`.
  - Overflow page counts automatically refresh `$PAGES$` headers/footers (#182).

---

## 4. Database Storage & Safe Opt-In Schema (`album_text_blocks`)

### 4.1 SQLite Table Schema (Per-Country DB: `Albums/<Country>/<Country>.db`)

Added as **Optional Schema Upgrade #6 (`album_text_blocks_table`)**, gated behind the existing `DB-01` / `#178` safety infrastructure:

- Never silently alters existing country databases on startup.
- Surfaced via `GET /api/db-upgrade-status` and the Review UI **Optional Database Update** dialog.
- Creates a verified `VACUUM INTO` backup in `db_backups/` and runs `PRAGMA integrity_check` before committing, with automatic rollback & file restore on any error.
- Newly created country databases include the table immediately.

```sql
CREATE TABLE IF NOT EXISTS album_text_blocks (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    country            TEXT    NOT NULL,
    title              TEXT    NOT NULL,
    anchor_type        TEXT    NOT NULL DEFAULT 'country_intro',
        -- Supported values (Phase 1+):
        --   'country_intro'    (standalone page(s) right after cover, before stamps)
        --   'standalone_page'  (standalone page(s) placed by year/section or sort_order)
        --   'series_above'     (placed above a specific series header/stamps)
        --   'series_below'     (placed below a specific series's last stamp row)
        --   'appendix'         (standalone page(s) after the final stamp page)
        -- Reserved for future expansion (schema-ready):
        --   'year_before', 'year_after', 'stamp_above', 'stamp_below'
    anchor_key         TEXT    NOT NULL DEFAULT '',
    sort_order         INTEGER NOT NULL DEFAULT 0,
    enabled            INTEGER NOT NULL DEFAULT 1,
    page_break_before  INTEGER NOT NULL DEFAULT 1,
    page_break_after   INTEGER NOT NULL DEFAULT 1,
    body_markdown      TEXT    NOT NULL DEFAULT '',
    style_json         TEXT    NOT NULL DEFAULT '{}',
        -- Serialized TextBlockStyle JSON:
        -- { font, size_pt, align, color, pad_l, pad_r, vspace, line_spacing,
        --   format, columns, column_gap, column_flow, column_rule,
        --   column_rule_color, title_span, box_border, box_border_color,
        --   box_fill, box_pad, keep_together }
    source             TEXT    NOT NULL DEFAULT 'manual',
        -- 'manual' | 'wikipedia' | 'grokipedia'
    created_at         TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at         TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE INDEX IF NOT EXISTS idx_album_text_blocks_country_anchor
    ON album_text_blocks (country, anchor_type, anchor_key, sort_order);
```

### 4.2 Relationship to `wikipedia_cache.db`

- `wikipedia_cache.db` remains the read-through cache for fetched Wikipedia / Grokipedia articles.
- Clicking **Import from Wikipedia / Grokipedia** in the Text Blocks manager imports the content into an editable `album_text_blocks` row (`anchor_type = 'country_intro'`, `source = 'wikipedia' | 'grokipedia'`, with `#` headings preserved as Markdown).
- Once imported, the collector owns that text block (edits are never overwritten unless the user explicitly re-imports with confirmation).
- Enabled `country_intro` rows render independently of `print_flag_cover`, cleanly decoupling country postal history pages from the flag cover toggle! Legacy `wikipedia_cache.db` auto-emission remains as a fallback when no `country_intro` block exists and `include_wikipedia = true`.

---

## 5. Album Generator Injection Points

During `generate_album_pages` (`src/album_globals/generator.rs` & `src/album_utils/globals.rs`):

1. **Load enabled blocks** for the active country from `album_text_blocks` (returning empty if the DB has not opted in).
2. **Cover Page** (if `print_flag_cover = true`).
3. **Country Intro Blocks** (`anchor_type = 'country_intro'`, ordered by `sort_order`).
4. **Standalone / Divider Pages** (`anchor_type = 'standalone_page'`, positioned by optional year `anchor_key` or explicit order).
5. **Series-Anchored Blocks** (`series_above` before the series header; `series_below` after the series's final stamp row).
6. **Appendix Blocks** (`anchor_type = 'appendix'`, after the final stamp page).

---

## 6. Review UI Design: Text Blocks Manager & Quick Series Action

### 6.1 Entry Points

1. **Album & PDF Generation Card (`compare.html`)**: **Text Blocks…** button with live enabled-count badge (e.g., `Text Blocks (2)`).
2. **Quick Series Shortcut (Compare Left Panel / Edit Stamp)**: compact **+ Series Note** link next to the active stamp's Series header that opens the manager pre-filled for `series_above` / `series_below` on that series.

### 6.2 Text Blocks Manager Dialog Layout

Two-pane modal matching the tabbed **Edit Stamp** and **Stamp Style** dialogs:

```text
+-------------------------------------------------------------------------------+
|  Album Text Blocks — Switzerland                            [+ New] [Import]  |
+---------------------------+---------------------------------------------------+
| BLOCKS (3)                | Title: [ Postal History of Switzerland         ]  |
|                           | Placement: [ Country Intro (Standalone Page) v ]  |
| [✓] Postal History        | Series/Year: [ (none)          ]  [✓] Enabled     |
|     Country Intro · 2-Col | Page Break: [✓] Before  [✓] After                 |
|     [↑] [↓]               +---------------------------------------------------+
|                           | [ Style, Columns & Box ▾ ]                        |
| [✓] 1850 Rayon Notes      |  Font [TN v] Size [11] Align [Justified v] Color  |
|     Above Series · Box    |  Columns [2 (50/50) v] Gap [6] Flow [Balanced v]  |
|     [↑] [↓]               |  [✓] Span H1 Title   [ ] Vertical Rule            |
|                           |  [ ] Frame/Shaded Box (Border, Fill, Padding)     |
| [ ] Appendix Sources      +---------------------------------------------------+
|     Appendix (Disabled)   | Toolbar: [H1][H2][B][I][• List][1. List][>][---]  |
|                           |          [Col Split]   [Edit | Split | Preview]   |
|                           +-------------------------+-------------------------+
|                           | # Postal History...     |  Postal History         |
|                           | Before 1849, each       |  Before 1849 | 1849 Fed |
|                           | **Swiss canton**...     |  Swiss...    | postal...|
+---------------------------+-------------------------+-------------------------+
|  [ Delete Block ]                      [ Test Render Page ]  [ Cancel ] [Save]|
+-------------------------------------------------------------------------------+
```

### 6.3 Backend REST Endpoints (`src/review_ui/http_handlers.rs`)

| Method & Route                           | Purpose                                                                                                           |
| ---------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `GET /api/text-blocks`                   | List all `album_text_blocks` for the active country (plus available series names & years for the anchor picker).  |
| `POST /api/text-blocks/save`             | Create or update a text block (validating `TextBlockStyle`, column ratios, and `anchor_type`).                    |
| `POST /api/text-blocks/delete`           | Delete a text block by `id`.                                                                                      |
| `POST /api/text-blocks/reorder`          | Persist updated `sort_order` values.                                                                              |
| `POST /api/text-blocks/import-wikipedia` | Fetch/load Wikipedia or Grokipedia content for the country/topic and return Markdown ready to save.               |
| `POST /api/text-blocks/preview`          | Dry-run render the draft text block through `native_pdf` and return `{ ok, page_count, warnings, preview_html }`. |

---

## 7. Phased Implementation Plan

Each phase uses its own GitHub issue and `feature/issue-<num>-<short-name>` branch (`AGENTS.md §4`):

### Phase 1A: Native PDF Unified Text Block Engine (`NATIVE_TEXT_BLOCK_START/END`) — **IMPLEMENTED (#191)**

- Add `src/native_pdf/text_block.rs` + `src/native_pdf/text_block_tests.rs`:
  - Practical Markdown parser (headings, bold/italic/bold-italic/code spans, lists, blockquotes, horizontal rules, `:::column` splits).
  - Span-aware word wrapping, true `JUSTIFIED` alignment, multi-column layout (`columns=1|2|3|60:40`, `balanced`/`sequential`/`manual`, `title_span`, `column_rule`), optional callout box framing/fill, and orphan-safe multi-page flow.
- Wire `NATIVE_TEXT_BLOCK_START/END` and `COLOUR_PAGE_TEXT` / `COLOR_PAGE_TEXT` into `src/native_pdf/albumeasy.rs` (and `src/native_pdf/album.rs`).
- Upgrade legacy `PAGE_TEXT_PARAGRAPH_START` to share true justification and automatic multi-page continuation.
- Add conformance fixture family `tests/fixtures/albumeasy/text-block-v1/` (all variations + `all-in-one-compare` + `*-native.pdf`) and `tests/native_pdf_text_block.rs`.

### Phase 1B: AlbumEasy Page-Level Column Compatibility (`PAGE_COLUMN_START` / `NEXT` / `STOP`) — **IMPLEMENTED (#192)**

- Implement region-scoping column state in `src/native_pdf/albumeasy.rs` so existing AlbumEasy `.txt` scripts using `PAGE_COLUMN_START` / `PAGE_COLUMN_NEXT` / `PAGE_COLUMN_STOP` render both text columns and mixed stamp+text columns (matching [`docs/easy/Columns.txt`](../easy/Columns.txt)).
- Add conformance fixture family `tests/fixtures/albumeasy/columns-v1/` (Pass 1 AlbumEasy reference + Pass 2 native & raw proofs) and `tests/native_pdf_columns.rs`.

### Phase 2: SQLite `album_text_blocks` Opt-In Table & Generator Integration — **IMPLEMENTED (#193)**

- Add optional migration #6 (`album_text_blocks_table`) in `src/db_utils/migrations.rs` & `src/db_utils/init.rs` with verified backup/rollback tests.
- Add `TextBlock` CRUD helpers and inject enabled blocks in `src/album_globals/generator.rs` with `.stampalbum` (`NATIVE_TEXT_BLOCK_START/END`) + `.txt` graceful fallback (including `PAGE_COLUMN_START/NEXT/STOP` projection for 2-column blocks).

### Phase 3: Review UI Text Blocks Manager & Wikipedia Bridge — **IMPLEMENTED (#194)**

- Add `/api/text-blocks/*` endpoints in `src/review_ui/http_handlers.rs`.
- Build the **Text Blocks** manager modal (Markdown toolbar, Style/Columns/Box panel, Wikipedia/Grokipedia import, Live Preview, Test Render) + **+ Series Note** quick action in `src/review_ui/views/`.
- Add UI HTML/JS and HTTP handler tests.

### Phase 4: Help Manual, Docs & Website Gallery Sync

- Update `docs/guides/ALBUMEASY_VS_NATIVE_PDF_COMMAND_COMPARISON.md` and `docs/guides/NATIVE_PDF_COMMAND_CHECKLIST.md`.
- Update `docs/manual/src/sections/` (collector-friendly Text Blocks guide + Command Catalog entries) and rebuild `StampAlbumGenerator2HelpManual.pdf`.
- Sync `text-block-v1` (and `columns-v1`) fixtures & thumbnails to `StampAlbumGen2-website` via `scripts/sync_fixture_to_site.ps1`.
- Verify Linux & Windows (`--features rfd`) builds, clippy, and full test suite.
