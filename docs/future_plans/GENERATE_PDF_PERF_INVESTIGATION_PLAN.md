# Investigation & Optimization Plan: Slow "Generate PDF Now" Pre-Render Pipeline (Issue #204)

**Status:** Complete on branch `perf/issue-204-generate-pdf-pipeline` — **All Phases 0–5 Done & Verified!** (`42fae547`, `7f828bba`, `41ea98f5`, `9f6c88a2` + `8e1e8975`, `de346a2f`, `9c22888a`, `933b4f24`, `423c1a74`, `dd476667`, `2e3ad7d7` + `bf7da6a6`, `b02d9b43`)  
**GitHub Issue:** [#204 — `perf(review-ui): investigate and optimize slow 'Generate PDF Now' pre-render pipeline`](https://github.com/amhbamhb/StampAlbumGen2/issues/204)  
**Backlog ID:** `PERF-01` ([`DEFERRED_UX_AND_CLI_BACKLOG.md`](DEFERRED_UX_AND_CLI_BACKLOG.md))  
**Scope:** End-to-end Review UI PDF generation (`POST /generate-pdf-now` in Compare view & `POST /api/generate-pdf-now` in Bootstrap view), album layout generation, SQLite loading, asset/placeholder/cover preparation, `.stampalbum` validation/conversion, and Native PDF image/text preparation.

---

## 1. Executive Summary

Although the Native PDF writer itself (`oxidize-pdf`) is fast, clicking **Generate PDF Now** in the Review UI currently executes **massive redundant work before a single PDF page is written**. Our full code audit uncovered **10 confirmed real bottlenecks** and **6 conditional/potential bottlenecks** across every layer of the pipeline.

### What Issue #205 (`.stampalbum`-Only Split) Mitigated vs. What Still Remains

You are right that splitting `.txt` and `.stampalbum` in Issue #205 (PR #229 / `v1.16.13`) helped partially:

- **What #205 improved:**
  - Eliminated the **second** `convert_txt_to_stampalbum()` pass inside `pdf_runner::generated_artifacts_from_path()` (`src/album_globals/pdf_runner.rs:343-357`) when rendering a `.stampalbum` file directly.
  - Added a direct-render shortcut (`active_converted_stampalbum_for_direct_render`) for already-converted legacy `.stampalbum` albums when the DB hasn't changed, filters are "All", and sort/year match.
- **What STILL slows down every click (even in `.stampalbum`-only mode):**
  1. The **frontend** still forces a full-country DB load (`reviewPdfFilters.refresh()` → `GET /api/review-pdf-options` → `load_stamps(conn, None, None)`) **on every button click before `/generate-pdf-now` is even sent** — even on direct renders or 1-year ranges.
  2. Status & repair checks added in #205 (`active_converted_stampalbum_for_direct_render` + pre-render `inspect_album_format_status` + post-render `inspect_album_format_status`) now trigger up to **3 extra full `.stampalbum` parse + layout validation runs** per click (including a bug where `is_valid_stampalbum_file` runs even when `legacy_txt_file.is_none()`!).
  3. Whenever the layout is regenerated from SQLite (which is **always** the case for native `.stampalbum`-only albums and after any DB edit, year filter, emission filter, or sort change), the generator still hits:
     - **`clean_text()` compiling 11 `Regex` objects on every call** (~1–3 million regex compilations per 1,000 stamps!),
     - **`resolve_album_image_path()` reading & triple-parsing `config.toml` 3–4× per stamp**,
     - **O(N²) unindexed SQLite full-table scans** (4–5+ queries per stamp + unindexed `colnect_stamps` `LIKE` scans),
     - **Coat of Arms `.png` cache-miss bug** triggering up to 7 live HTTPS calls on every click,
     - **Placeholder regeneration** reloading `DejaVuSans.ttf` (~750 KB) 2× per placeholder and overwriting + full-decoding every PNG unconditionally,
     - **Bootstrap `/api/generate-pdf-now`** calling `normalize_album_images_for_pdf()`, which full-decodes every image in `Albums/<country>/images/` and then silently fails writing `*.tmpimg`.

---

## 2. End-to-End Request Flow & Hotspot Map

![End-to-End Request Flow & Hotspot Map](images/issue204_pipeline_hotspot_map.png)

> *High-resolution source image: [`images/issue204_pipeline_hotspot_map.png`](images/issue204_pipeline_hotspot_map.png)*

---

## 3. Confirmed Real Bottlenecks (Verified in Code)

### Finding 1 (P0 — Extreme CPU): `clean_text()` Compiles 11 `regex::Regex` DFAs on Every Call
- **Where:**
  - `src/album_utils/text_utils.rs:4-65` (`clean_text`)
  - Hot callers: `src/album_globals/generator/stamp_text.rs:349, 351, 357, 431, 435, 446, 451, 595, 847` (8–11× per `build_stamp_text_with_policy`), `src/album_globals/generator/page_gen/row_emit.rs:298, 399, 401, 403, 438, 518, 684`.
- **Root Cause:** Every invocation compiles 11 brand-new regex DFAs (`[Ââ]([½…¥])`, 9 dynamic `(\d)(fraction)` regexes inside a loop, and `\s+`) — even when given an empty string `""` (common for optional fields like `mint_condition`, `unused`, `used`, `colnect_face_value`).
- **Amplification:** Because `build_stamp_text_with_policy()` is called 8–30× per stamp during partitioning, widening, diagnostics, and emission (Finding 9), `clean_text()` runs ~80–300× per stamp → **~880–3,300 regex compilations per stamp (~1–3 million per 1,000-stamp album)**.
- **Bonus safety fix:** Removes 3 production `.unwrap()` calls in `text_utils.rs` (violating `AGENTS.md` Rule 1).
- **Planned Fix:**
  - Early-return `if s.is_empty() { return String::new(); }`.
  - Pre-compile all 11 regexes once using `std::sync::LazyLock<Regex>` (or replace the whitespace collapse & ASCII fast-path without regexes at all).
  - Skip UTF-8 artifact & Unicode fraction passes completely when `s.is_ascii()`.

---

### Finding 2 (P0 — Extreme Disk/CPU): `config.toml` Loaded & Parsed 3–4× Per Stamp + 6× Per Series
- **Where:**
  - `src/file_utils.rs:10-48` (`resolve_runtime_albums_root`, `resolve_album_dir`, `resolve_album_image_path`)
  - Hot callers: `src/album_globals/generator/page_gen/series.rs:100, 142, 208`; `src/album_globals/generator/page_gen/row_emit.rs:374`.
  - `src/album_globals/generator/helpers/stamp_loader.rs:329-330` (`load_effective_config` inside per-series loop).
  - `src/config/loader.rs:201-317` (`load_config`) & `1049-1221` (`load_config_with_override`).
  - `src/config/native_pdf_loader.rs:87-163` (`load_effective_native_pdf_config` — called 5× per click).
- **Root Cause:**
  - When `STAMP_ALBUMS_ROOT` env var is unset (normal case), every `resolve_album_image_path()` call calls `load_config("config.toml")`: walks up to 16 parent directories, reads `config.toml` from disk, scans for duplicate keys, parses TOML **3 times**, and serializes TOML **1 time**! For 1,000 stamps that is **3,000–4,000 disk reads + 9,000–12,000 TOML parses**.
  - Inside `fetch_and_filter_stamps_impl` (called once **per series**), `load_effective_config("config.toml")` executes **6 TOML parses + 3 TOML serializations + 2 disk reads** whenever a per-album `config.toml` exists.
- **Planned Fix:**
  - Pass the already-resolved `album_dir: &Path` (computed once in `PageGenerationContext` at `page_gen/mod.rs:544`) into a helper `resolve_image_path_in_album_dir(album_dir, raw_path)` for all hot loops.
  - Resolve `default_catalog_code` and `Config` / `EffectiveNativePdfConfig` **once per request** and pass references down into `stamp_loader`, `page_gen`, `cover_page`, `placeholder_image`, and `pdf_runner`.
  - Internally inside `load_config()`, remove the redundant discard-only parse (`let _value: toml::Value = toml::from_str(&content)?;` at line 230 immediately followed by parsing the same string again at line 254).

---

### Finding 3 (P0 — O(N²) Scaling): Unindexed SQLite Scans, Ignored `_year` Filter & 4–5+ N+1 Queries Per Stamp
- **Where:**
  - `src/db_utils/init.rs:101-171` & `src/db_utils/migrations/schema.rs:340-416` (no indexes on `series`, `year`, `sg_number`).
  - `src/db_utils/operations.rs:238-291` & `crates/stamp_album_db/src/queries.rs:5-54` (`get_stamps_by_series` ignores `_year`).
  - `src/album_globals/generator/page_gen/mod.rs:616` & `651` (duplicate `get_all_series` call; line 616 result `_series_list` is discarded).
  - `src/album_globals/generator/helpers/stamp_loader.rs:211-261` (`load_stored_colnect_meta` runs **2 identical full-table-scan queries** per stamp).
  - `src/album_globals/generator/page_gen/row_emit.rs:527-569` (`resolve_heading_catalog_code` runs a **3rd identical full-table-scan query** per stamp).
  - `src/colnect/db.rs:114-221` (`get_colnect_info` runs unindexed `WHERE sg_number LIKE (?1 || '%')` full scan of `colnect_stamps` + up to 20 extra `SELECT sg_number` queries per unlinked stamp + `hydrate_catalog_codes` per match).
- **Root Cause:** Every stamp loaded from a country DB triggers multiple unindexed full-table scans of `stamps` AND (for unlinked stamps) full-table scans of `colnect_stamps`. Even a 1-year PDF (`1976..=1976`) scans every series in the entire database because `get_stamps_by_series` ignores `_year`.
- **Planned Fix:**
  - Add additive, backward-compatible auto-migrated indexes (`CREATE INDEX IF NOT EXISTS`):
    - `idx_stamps_series_year_sg ON stamps(series, year, sg_number)`
    - `idx_stamps_year ON stamps(year)`
  - Honor `start_year`/`end_year` directly in SQL `WHERE` clauses so single-year PDFs only touch rows in that year range.
  - Check `table_has_column(conn, "stamps", "native_style_json")` **once** per load, and fetch all stamp columns + `rowid` + `catalog_code` + all 27 Colnect columns + optional `native_style_json` in **one single `SELECT`** — eliminating all 3×N `stamps` self-queries (`load_stored_colnect_meta` ×2 and `resolve_heading_catalog_code` ×1).
  - Bulk-load `colnect_stamps` and `colnect_catalog_codes` (or fetch `sg_number` in the candidate `SELECT` and pre-index by normalized `sg_number` in a `HashMap` in memory when unlinked stamps exist), eliminating all `LIKE (?1 || '%')` full-table scans and 20-candidate sub-queries.
  - Remove the unused `_series_list = get_all_series(...)` call at `page_gen/mod.rs:616`.

---

### Finding 4 (P0 — Pre-Flight Full-Country DB Scan on Every Click): `reviewPdfFilters.refresh()` Before `/generate-pdf-now`
- **Where:**
  - `src/review_ui/views/compare_convert.js:164-174` (`generatePdfNowReview`)
  - `src/review_ui/views/pdf_filters.js:36-68`
  - `src/review_ui/http_handlers/matcher.rs:687-707` (`GET /api/review-pdf-options`)
  - `src/album_globals/selection.rs:62-96` (`colnect_pdf_options`)
- **Root Cause:** Clicking **Generate PDF Now** in Compare view ALWAYS awaits `reviewPdfFilters.refresh()` before calling `/generate-pdf-now`. That endpoint calls `colnect_pdf_options()` → `load_stamps(conn, None, None)`, which hydrates **every stamp in every series across all years** just to collect distinct `colnect_emission` and `colnect_format` strings!
  - Runs even when filters were already loaded on page boot (`compare.js:3377`), even when all filters are "All", even for a 1-year range, and even on a direct `.stampalbum` render!
  - When filters ARE active, `/generate-pdf-now` then runs `prepare_pdf_stamps()` (`pdf_convert.rs:454`), doing the full `load_stamps()` a **second** time.
- **Planned Fix:**
  - Replace `colnect_pdf_options()`'s full `load_stamps()` hydration with a dedicated lightweight SQL query (`SELECT DISTINCT` over `stamps` LEFT JOIN `colnect_stamps` preserving exact precedence and unknown/empty handling) — drops `/api/review-pdf-options` from seconds to **< 2 ms**.
  - On the frontend, only call `reviewPdfFilters.refresh()` if filters haven't loaded yet or were dirtied by a DB edit/import (`apply-matches`, `save-left-stamp`, `colnect-import`, `db-restore`).

---

### Finding 5 (P0 — 3–4× Full `.stampalbum` Parse/Layout Per Click): Redundant Validation Calls
- **Where:**
  - `src/review_ui/http_handlers/pdf_convert.rs:127-133` (`is_valid_stampalbum_file`), `223-269` (`active_converted_stampalbum_for_direct_render`), `271-364` (`inspect_album_format_status`), `487-495` & `592`.
  - `src/review_ui/http_handlers/bootstrap.rs:592-594` & `641-642`.
  - `src/native_pdf/albumeasy/mod.rs:77-130` (`validate_file_with_config` → `build_pages_with_config`).
- **Root Cause:** On a single click of `/generate-pdf-now`:
  1. `active_converted_stampalbum_for_direct_render()` calls `is_valid_stampalbum_file()` → runs full `build_pages_with_config()` (**Parse/Layout #1**).
  2. Immediately on the next line (`pdf_convert.rs:495`), `inspect_album_format_status()` calls `is_valid_stampalbum_file()` **again** (**Parse/Layout #2**) — AND because `!is_valid_stampalbum_file(...)` is evaluated *before* `&& let Some(ref txt_name) = legacy_txt_file` (line 288-290), it executes the entire validation even when `legacy_txt_file` is `None` (where the `if` branch is completely unreachable!).
  3. Actual PDF render runs `build_pages_with_config()` (**Parse/Layout #3**).
  4. Post-render (`pdf_convert.rs:592`), `inspect_album_format_status()` runs `is_valid_stampalbum_file()` **a 4th time** on the file that literally just rendered cleanly!
  - Additionally, `is_converted_legacy_stampalbum()` (line 135) and `saved_sort_order_in_stampalbum()` (line 202) read the entire `.stampalbum` file into memory just to inspect the first 8 / 60 lines.
- **Planned Fix:**
  - Short-circuit `if let Some(ref txt_name) = legacy_txt_file && !is_valid_stampalbum_file(...)` in `inspect_album_format_status` (instant zero-cost skip for all `.stampalbum`-only albums!).
  - Share the already-computed validation result within `/generate-pdf-now` and skip post-render re-validation when rendering just succeeded cleanly.
  - Check `is_converted_legacy_stampalbum()` BEFORE `is_valid_stampalbum_file()` inside `active_converted_stampalbum_for_direct_render()` (skipping validation entirely for non-legacy `.stampalbum` files).
  - Switch `is_converted_legacy_stampalbum()` and `saved_sort_order_in_stampalbum()` to `BufReader::lines().take(N)` (matching `is_exported_legacy_txt_file`).

---

### Finding 6 (P1 — Bootstrap Only): `normalize_album_images_for_pdf()` Full-Decodes Every Album Image and Silently Fails
- **Where:**
  - `src/review_ui/http_handlers/bootstrap.rs:590`
  - `src/image_downloader.rs:212-272` (`normalize_album_images_for_pdf`)
- **Root Cause:** Every Bootstrap **Generate PDF Now** click opens and full-decodes **every image file** in `Albums/<country>/images/` to `RGBA8` regardless of year range, then calls `rgba.save(&path.with_extension("tmpimg"))`. Because `.tmpimg` is not a recognized image format extension, `image::ImageBuffer::save()` **always returns `Err(Unsupported)`**, which is silently ignored. **100% of this work does nothing** while burning seconds of CPU and disk I/O.
- **Planned Fix:**
  - Remove the `normalize_album_images_for_pdf` call from `bootstrap.rs:590` (or restrict it strictly to legacy `albumeasy` Qt renderer mode *and* fix the temp filename format if ever kept — Compare view already never calls it).

---

### Finding 7 (P1 — Blocking Network Calls on Every Click): Coat of Arms `.png` Cache-Miss Bug + Double Flag Decode
- **Where:**
  - `src/flagdb/coat_of_arms.rs:24, 59-77, 105-147, 371-395` (`ensure_coat_of_arms_with_fetcher`, `copy_coa_for_album`)
  - `src/flagdb/assets.rs:118, 222-231` (`ensure_flag`, `copy_to_album`)
  - `src/flagdb/mod.rs:30-55` (`country_to_code`)
- **Root Cause:**
  1. `ensure_coat_of_arms_with_fetcher()` checks `candidates` ONLY for `{alpha}.svg` (lines 24, 61, 105). When the preferred source (`countries.nexperts.nl/coa/{alpha}.png`, lines 117-130) succeeds, only `{alpha}.png` exists on disk. On every subsequent PDF generation, `{alpha}.svg` does not exist → **triggers live external HTTPS requests** (up to 7 sequential calls if nexperts fails or times out when offline!).
  2. `copy_coa_for_album()` full-decodes the CoA PNG with `image::open()` just to check `w < 600`, then unconditionally copies it to `Albums/<country>/images/coat_of_arms.png`.
  3. `ensure_flag()` + `copy_to_album()` read and **full-decode** the cached flag PNG **twice** and call `sync_all()` (`fsync`) on every click even when `flag_placeholder.png` already matches.
  4. `country_to_code()` clones the full ISO map and re-reads `flag_codes.json` from disk twice per generation.
- **Planned Fix:**
  - Check `{alpha}.png` alongside `{alpha}.svg` in `ensure_coat_of_arms_with_fetcher()` (respecting `flag_cover_overwrite_coa`).
  - Use header-only `into_dimensions()` instead of `image::open()` in `copy_coa_for_album()`, and skip copying/`fsync`ing `flag_placeholder.png` & `coat_of_arms.png` when target already exists with matching size/mtime (unless overwrite is enabled).
  - Only full-decode flag bytes on initial download, not on every local cache hit.
  - Cache the loaded ISO country map in `OnceLock`.

---

### Finding 8 (P1 — Albums with Missing Images): Placeholder Generation Uncached TTF + Unconditional Overwrite + Decode-Back
- **Where:**
  - `src/placeholder_image.rs:225-275` (`load_fallback_font`), `278-379` (`draw_text`), `620-834` (`ensure_placeholder_image_for_stamp_with_hint`)
  - `src/album_globals/generator/page_gen/series.rs:211-242` & `row_emit.rs:466-473, 676-753`
- **Root Cause:** For every stamp lacking a real local image:
  1. Unconditionally calls `load_config("config.toml")` and discards `_placeholder_overwrite` (lines 668–669).
  2. Unconditionally sets `need_create = true` whenever `explicit_mapping` is true (always true from `series.rs` & `row_emit.rs`), rewriting the PNG on disk every run.
  3. Calls `load_fallback_font()` twice per placeholder (`draw_text` for title + year), reading & parsing the ~750 KB `DejaVuSans.ttf` file from disk **twice per missing stamp** (zero caching despite the misleading comment `// Load font (cached per-call)`).
  4. Saves the PNG to disk, then immediately calls `image::open(&placeholder_path)` (**full PNG decode back from disk**) just to assert `saved.dimensions() == (px_w, px_h)`.
  5. Issues an individual auto-committed SQLite `UPDATE stamps SET image_width_px = ...` per placeholder (per-row `fsync`!), without persisting `image_path` so the next run triggers `try_generate_row_placeholder` again.
- **Planned Fix:**
  - Cache `FontArc` in a `std::sync::OnceLock<Option<FontArc>>`.
  - Skip regenerating an existing placeholder PNG when `placeholder_always_overwrite` is false and its header dimensions (`into_dimensions()`) already match `(px_w, px_h)` (and the label key matches).
  - Remove the redundant `load_config("config.toml")` and post-save `image::open()` decode-back (we literally just built the `RgbaImage` of size `px_w × px_h` in memory!).
  - Batch all discovered dimension updates into a **single SQLite transaction** at the end of prepass.

---

### Finding 9 (P1 — Generator Layout CPU): O(R²) Row Partitioning, Wasted Diagnostics & 8–30× Text Rebuilds
- **Where:**
  - `src/album_globals/generator/page_gen/series.rs:376-562` (`partition_into_rows`, `calc_series_total_h`, `partition_and_widen_series_rows`)
  - `src/album_globals/generator/page_gen/row_emit.rs:65-84, 259-274, 318-360` (`emit_row_meta_diagnostics`), `390-396`
  - `src/album_globals/generator/stamp_text.rs:128-136, 314-1106`
  - `src/image_utils.rs:116-124` (`get_image_dimensions` doing full pixel `decode()` instead of header-only `into_dimensions()`)
- **Root Cause:**
  1. `partition_into_rows()` recomputes `stamp_content_width_with_policy()` for **all prior stamps in `cur_row`** every time a new stamp is appended (O(R²)), then loops over all rows calling it **again** to compute `all_fit` (discarded at line 526!).
  2. `emit_row_meta_diagnostics()` computes `stamp_content_width_with_policy()` for every stamp in the row **before** checking `if config.show_stamps_per_row.unwrap_or(false)` (false by default!).
  3. `build_stamp_text_with_policy()` is re-invoked across partitioning, widening (up to 5 trials), header prep, diagnostics, and emission — re-parsing `native_style_json` via `serde_json::from_str`, rebuilding `HashSet` via `config.effective_colnect_detail_field_set()`, calling `clean_text()` ~10×, and word-wrapping every time.
  4. `get_image_dimensions()` performs a **full pixel decode** (`reader.decode()`) instead of header-only `into_dimensions()`, called 2× per stamp missing `image_width_px` in `series.rs:107, 156`.
- **Planned Fix:**
  - Guard `emit_row_meta_diagnostics()` at the top with `if !config.show_stamps_per_row.unwrap_or(false) { return; }`.
  - Switch `get_image_dimensions()` to `ImageReader::open(path)?.with_guessed_format()?.into_dimensions()`, and cache discovered dimensions in `prepass_estimate_and_placeholders()` instead of calling `estimate_real_dimensions()` twice per stamp.
  - Pre-parse `StampNativeStyle` and `effective_colnect_detail_field_set()` once per stamp/series; accumulate `row_width` incrementally in `partition_into_rows()` (O(R) instead of O(R²)) and memoize per-stamp `(width, height, built_text)` keyed by `caption_max_width_mm`.

---

### Finding 10 (P2 — Native PDF Image/Memory Overhead): Uncached PNG Re-Encoding & Buffer Cloning
- **Where:**
  - `src/native_pdf/stamp_image.rs:277-371` (`StampImageSettings::prepare`)
  - `src/native_pdf/renderer.rs:849-889` (`save_pdf`) & `1080-1115` (`write_imported_album_pdf`)
- **Root Cause:**
  1. Every PNG (every placeholder, flag, coat of arms, PNG scan) is full-decoded to `RGBA8` and re-compressed in `oxidize_pdf::Image::from_rgba_data()`, with **zero deduplication**: if `no_image_placeholder.png` or a repeated image appears 200 times, it is decoded, re-compressed, and embedded 200 separate times.
  2. `write_imported_album_pdf()` eagerly loads every prepared image for every page into RAM simultaneously, and `save_pdf()` calls `image.clone()` (`renderer.rs:856`) because it iterates `&stamps` instead of consuming `stamps.into_iter()`, doubling peak image memory.
- **Planned Fix:**
  - Add a per-document prepared-image cache keyed by `(canonical_path, grayscale, rotation_deg, shaped_matte_fill_rgb)` so repeated PNGs/placeholders are decoded and compressed **once** (and investigate sharing PDF XObjects if `oxidize-pdf` supports document-level image resource reuse).
  - Consume `PreparedPdfPage` / `stamps` by value (`into_iter()`) in `save_pdf()` to eliminate full-buffer `image.clone()`.

---

## 4. Potential / Conditional Bottlenecks & UX Traps

| ID | Area | Where | Condition & Impact | Planned Handling |
|---|---|---|---|---|
| **P-1** | **Triple `.tmp` file round-trip + discarded prose conversion notes** | `page_gen/mod.rs:308-432`, `postprocess.rs:8-26`, `convert.rs:830-1544` | Even in `StampAlbumOnly` mode, generator writes `.tmp` → reads/rewrites in `center_tmp_pages` → re-reads to count `"STAMP"` lines → re-reads in `convert_txt_to_stampalbum` (allocating `ConversionChange` prose strings that are immediately discarded!) → writes `.stampalbum` → `pdf_runner` re-reads `.stampalbum`. | Keep in-memory `String` buffer through centering + conversion in `finalize_output_file` (or skip prose `ConversionChange` building in silent mode) and count stamps during generation. |
| **P-2** | **Timestamped backup file accumulation** | `convert.rs:1512`, `file_utils.rs:124-150`, `pdf_convert.rs:22-109` | Every regeneration creates `<name>.created-<ts>.stampalbum`; over dozens of clicks, `read_dir(album_dir)` scans an ever-growing directory. | Optional retention cap (e.g., keep last N backups or only back up when content actually changed via hash/byte compare). |
| **P-3** | **Single-threaded HTTP server + Bootstrap false disconnect reload** | `review.rs:20`, `bootstrap.rs:17`, `bootstrap.js:45-62`, `compare.js:255-271`, `review_common.js:207-272` | While `/generate-pdf-now` blocks the single `tiny_http` thread, Compare queues `/runtime-log` every 1.2s without an in-flight guard, and Bootstrap's `bootstrapHealthMonitor` does NOT pause on `bootstrapPdfRequestInFlight` — if generation takes > ~19s, it flags "Connection lost" and reloads the page! | Pause both `bootstrapHealthMonitor` and `runtimeLog` polling while a PDF request is in flight (and add an `inFlight` guard in `review_common.js`). Longer-term: evaluate running PDF generation on a worker thread with a dedicated SQLite connection so `/health` and live `/runtime-log` remain responsive. |
| **P-4** | **Bootstrap `init_db()` full-table schema scans on every click** | `bootstrap.rs:574`, `db_utils/migrations/schema.rs:375-419` | Every Bootstrap PDF click runs `init_db()` → 4 `PRAGMA table_info` + full-table `UPDATE ... WHERE uniq_key IS NULL` + `GROUP BY uniq_key HAVING COUNT(*) > 1`. | Cache verified DB paths `(path, schema_version)` per process (or use `PRAGMA user_version` fast-path) so already-migrated DBs skip full-table `uniq_key` scans. |
| **P-5** | **Quadratic `MeasuredText::with_text` word-wrapping** | `src/native_pdf/text.rs:257-350`, `stamp_text.rs:262-302`, `emit.rs:44-84` | Wrapping re-encodes (`WinAnsiEncoding.encode_strict`) and re-measures the entire growing prefix string on every word (`O(W^2)`). Noticeable on long descriptions/captions and Wikipedia/Text Block paragraphs. | Measure single words + space width incrementally (keeping exact AFM kerning/width parity with unit tests). |
| **P-6** | **Embedded reference JPEG re-decode & high-DPI shaped matte flood-fill** | `image_utils.rs:65-76`, `stamp_image.rs:1049-1286` | `calc_mm_per_pixel_embedded()` decodes embedded `B4-s.jpg` on every call; `prepare_shaped_matte_and_grayscale()` clones full RGBA buffer for high-DPI shaped scans. | Memoize `calc_mm_per_pixel_embedded()` in `OnceLock`; profile shaped matte on high-DPI scans in Phase 0 before touching. |

---

## 5. Safety & Correctness Invariants ("Do Not Mess Anything Up")

Every optimization phase MUST uphold these non-negotiable invariants:

1. **Exact Output Parity:** Before and after each phase (except intentional bug fixes like CoA `.png` caching or Bootstrap removing broken `.tmpimg`), generated `.stampalbum` content and rendered PDF page count / layout coordinates must match identically on existing test suites and real albums (e.g., South Korea, Switzerland, Nova Scotia).
2. **Optional `stamps.native_style_json` Column:** Legacy user databases may not have `native_style_json` until the user opts into the DB upgrade (`schema.rs:81-82`). Consolidated SQLite queries MUST check `table_has_column(conn, "stamps", "native_style_json")` once and conditionally project it — never hard-require it.
3. **Catalog Code & `sg_number` Precedence:** User-edited `stamps.sg_number` and `stamps.catalog_code` take strict precedence over `colnect_stamps` fallback values (`stamp_loader.rs:413-418`, `row_emit.rs:542-568`). Store `db_catalog_code` explicitly during batch load rather than overwriting it during Colnect merge.
4. **Live Config Mutability:** Collectors can edit global or per-album `config.toml` via Config Editor between clicks without restarting Review UI. Always prefer **request-scoped passing** of loaded `Config` / `EffectiveNativePdfConfig` / `album_dir` over permanent uninvalidated globals; any cross-request cache must key on `(path, mtime, file_len)`.
5. **Cross-Platform Path Safety (Windows + Linux):** Always use `Path`/`PathBuf` and normalize emitted `.stampalbum` image paths to forward slashes (`images/...`). Watch `placeholder_image.rs:634` (currently hardcodes `Albums/...` instead of `resolve_album_dir`).
6. **`inspect_album_format_status` Repair Safety:** When **both** a `.stampalbum` and a legacy `.txt` exist, repair detection must still validate the `.stampalbum` file so malformed legacy conversions never lock out repair (regression-tested by `album_format_status_allows_repair_when_existing_stampalbum_is_invalid`).
7. **CoA Overwrite & Upscaling Semantics:** Checking `{alpha}.png` locally in `ensure_coat_of_arms_with_fetcher` must still respect `flag_cover_overwrite_coa = true` and `copy_coa_for_album`'s upscaling rule when an `.svg` sibling exists next to a `< 600 px` PNG.
8. **Misnamed Image Extensions:** Using `ImageReader::open(path)?.with_guessed_format()?.into_dimensions()` preserves magic-byte format detection (handles JPEGs saved with `.png` extension) while avoiding full pixel decode.
9. **SQLite Thread Safety:** `rusqlite::Connection` is `!Sync`. Any future Phase 5 background-thread PDF offload must open its own read/write connection with `busy_timeout` and WAL mode rather than sharing `input.conn`.

---

## 6. Phased Implementation & Verification Roadmap

![Safe Phased Optimization Roadmap (Phase 0 to Phase 5)](images/issue204_phased_roadmap.png)

> *High-resolution source image: [`images/issue204_phased_roadmap.png`](images/issue204_phased_roadmap.png)*

Each phase should be implemented, benchmarked, and verified independently (so any regression is isolated immediately):

### Phase 0 — Timing Instrumentation & Reproducible Benchmark Baseline *(Do First!)*
- Add lightweight `std::time::Instant` stage timing logged to `log_runtime_event` / `log::info!` (controlled cleanly, zero overhead) covering:
  1. `preflight_filters` (frontend + `/api/review-pdf-options`),
  2. `preflight_status_and_validation` (`active_converted_stampalbum_for_direct_render` + `inspect_album_format_status`),
  3. `db_load_and_enrichment` (`get_all_series` + `stamp_loader` + `colnect`),
  4. `cover_and_wikipedia` (`flagdb` + `coat_of_arms` + `wikipedia_cache`),
  5. `layout_and_placeholders` (`prepass`, `partition`, `placeholders`, `row_emit`),
  6. `staging_and_conversion` (`center_tmp_pages` + `convert_txt_to_stampalbum`),
  7. `native_pdf_parse_and_layout` (`build_pages_with_config`),
  8. `native_pdf_images_and_write` (`write_imported_album_pdf` + `save_pdf`),
  9. `post_status` (post-render `inspect_album_format_status`).
- Add a reproducible benchmark / timing test (e.g., 500–1,000 synthetic stamps across 40 series with mixed real images, placeholders, and Colnect records) so we record **exact ms per stage** before Phase 1 and after every subsequent phase.

### Phase 1 — Zero-Risk High-Impact Quick Wins *(Biggest Immediate Payoff, Minimal Risk)*
1. **`clean_text()` (`text_utils.rs`)**: `LazyLock<Regex>` + empty-string & ASCII fast paths (Finding 1).
2. **Eliminate per-stamp `config.toml` reloads (`file_utils.rs`, `page_gen/series.rs`, `row_emit.rs`, `config/loader.rs`)**: Pass `album_dir: &Path` into image path resolution; drop duplicate discard parse in `load_config` (Finding 2).
3. **Deduplicate & short-circuit `.stampalbum` validation (`pdf_convert.rs`, `bootstrap.rs`)**: Short-circuit `inspect_album_format_status` when `legacy_txt_file.is_none()`; check `is_converted_legacy_stampalbum` before validation; reuse validation result within a click; switch header sniffers to `BufReader::take(N)` (Finding 5).
4. **Remove broken `normalize_album_images_for_pdf` call in Bootstrap (`bootstrap.rs`)** (Finding 6).
5. **Fix CoA `.png` cache-miss bug & flag double-decode (`flagdb/coat_of_arms.rs`, `flagdb/assets.rs`, `flagdb/mod.rs`)** (Finding 7).
6. **Cache placeholder TTF font + remove decode-back & discarded `load_config` (`placeholder_image.rs`)** + header-only `get_image_dimensions()` (`image_utils.rs`) (Findings 8 & 9).
7. **Guard `emit_row_meta_diagnostics()` behind `show_stamps_per_row`** (`row_emit.rs`) (Finding 9).

### Phase 2 — Frontend Pre-Flight & Polling Hygiene
1. Replace `colnect_pdf_options()` full `load_stamps()` hydration with a fast `SELECT DISTINCT` SQL query (Finding 4).
2. Stop forcing `await reviewPdfFilters.refresh()` on every **Generate PDF Now** click unless filters are uninitialized or invalidated by a DB mutation (`compare_convert.js`, `pdf_filters.js`) (Finding 4).
3. Pause `bootstrapHealthMonitor` and `runtimeLog` polling during in-flight PDF generation, and add an `inFlight` guard to `createRuntimeLogController` (`bootstrap.js`, `compare.js`, `review_common.js`) (Potential P-3).

### Phase 3 — SQLite Indexing & Eliminating O(N²) Queries
1. Add auto-migrated indexes `idx_stamps_series_year_sg` and `idx_stamps_year` (`db_utils/init.rs`, `migrations/schema.rs`).
2. Honor `start_year`/`end_year` in SQL `WHERE` clauses (`db_utils/operations.rs`, `crates/stamp_album_db/src/queries.rs`, `stamp_loader.rs`).
3. Collapse the 3×N `stamps` self-queries (`load_stored_colnect_meta` ×2 + `resolve_heading_catalog_code` ×1) into the main `SELECT` with a one-time `table_has_column(..., "native_style_json")` check (Finding 3).
4. Bulk-load/index `colnect_stamps` & `colnect_catalog_codes` (eliminating unindexed `LIKE (?1 || '%')` scans and 20-candidate sub-queries) and pass `default_catalog_code` once per album instead of calling `load_effective_config()` per series (Findings 2 & 3).
5. Drop unused `_series_list = get_all_series(...)` at `page_gen/mod.rs:616` and avoid redundant `init_db()` full-table `uniq_key` scans on Bootstrap PDF clicks (Finding 3 & P-4).

### Phase 4 — Generator Layout Memoization, Placeholder Reuse & Streamlined Staging
1. Pre-parse `StampNativeStyle` and `effective_colnect_detail_field_set()` once per stamp/series; make `partition_into_rows()` incremental O(R) and memoize `(width, height, built_text)` per `(stamp_idx, caption_max_width_mm)` (Finding 9).
2. Skip rewriting existing placeholder PNGs when header dimensions already match `(px_w, px_h)` (unless `placeholder_always_overwrite = true`), and batch DB dimension updates into a single SQLite transaction (Finding 8).
3. Streamline `finalize_output_file` in `StampAlbumOnly` mode (avoid 3× disk round-trip on `.tmp` and skip building discarded prose `ConversionChange` records during automated generation) (Potential P-1).

### Phase 5 — Native PDF Image Deduplication, Memory & Optional Async Worker
1. Deduplicate prepared PNG/placeholder images in `write_imported_album_pdf()` by `(canonical_path, options)` and eliminate `image.clone()` in `save_pdf()` by consuming `stamps.into_iter()` (Finding 10).
2. Optimize `MeasuredText::with_text` word-wrapping to avoid O(W²) prefix re-encoding (Potential P-5).
3. Re-measure after Phases 1–4: if large multi-thousand-stamp albums still block the HTTP loop for > 2s, evaluate offloading `/generate-pdf-now` onto a worker thread with a dedicated SQLite connection so `/health` and live progress logs stay responsive (Potential P-3).

---

## 7. Verification Strategy

After **every phase**:
1. **Timing Benchmark Comparison:** Compare per-stage timings against the Phase 0 baseline (both synthetic 500–1,000 stamp benchmark and a real multi-year country album in Review UI).
2. **Exact Output Parity Check:** Diff generated `.stampalbum` files and rendered PDF page counts/geometry before vs. after on real albums (`South-Korea`, `Nova-Scotia`, etc.) and all frozen `tests/fixtures/albumeasy/*` fixtures.
3. **Full Quality Gates (`AGENTS.md`):**
   - `./format-and-check.sh`
   - `cargo clippy --all-targets -- -D warnings`
   - `cargo test --all`
   - `node --test tests/stamp_style_preview.test.cjs tests/review_ui_convert_export.test.cjs tests/review_ui_common.test.cjs tests/review_ui_security.test.cjs`
   - `cargo check --target x86_64-pc-windows-gnu --features rfd`
4. **Regression Tests for Every Fix:**
   - Unit test verifying `clean_text()` output parity on Unicode fractions, currency symbols, UTF-8 artifacts, quotes, and whitespace.
   - Unit test verifying CoA local `.png` cache hit makes **0** HTTP calls via mock `Fetcher`.
   - Unit test verifying `inspect_album_format_status` does not invoke validation when no legacy `.txt` exists, while still detecting malformed `.stampalbum` when legacy `.txt` is present.
   - Unit test verifying single-query `stamp_loader` preserves `stamps.catalog_code` and `stamps.sg_number` precedence and works on legacy DBs lacking `native_style_json`.
   - Unit test verifying `colnect_pdf_options` SQL fast-path returns identical emission/format lists to the full loader.

---

## 8. Step-by-Step Execution Log, Fixes & Measured Timings

### Item Status Tracker

| Step / Item | Target Findings | Status | Commit | Notes |
|---|---|---|---|---|
| **Phase 0** — Timing Instrumentation & Baseline | Baseline + `placeholder_image.rs` `resolve_album_dir` fix | **DONE** | `42fae547` | Added per-stage `Instant` timing logs in `pdf_convert.rs`, `bootstrap.rs`, `page_gen/mod.rs`, `native_pdf/albumeasy/mod.rs`; created isolated benchmark suite `tests/perf_generate_pdf_baseline.rs`; fixed 3 hardcoded `Path::new("Albums")` bugs in `placeholder_image.rs`. |
| **Step 1.1** — `clean_text()` Regex Caching | Finding #1 | **DONE** | `7f828bba` | Replaced 11 uncached `Regex::new().unwrap()` compilations in `src/album_utils/text_utils.rs` with a single-pass O(n) zero-regex, unwrap-free scan + unit parity tests in `text_utils_tests.rs`. **`layout_emit` 81×–90× faster** with bit-for-bit identical `.stampalbum` fingerprints across all 3 benchmarks! |
| **Step 1.2** — Eliminate per-stamp `config.toml` reloads | Finding #2 | **DONE** | `41ea98f5` | Added `resolve_image_path_in_album_dir(&Path, &str)` + cached `album_dir` on `PageGenerationContext`; loaded `default_catalog_code` once per album/selection instead of per-series `load_effective_config()`; removed duplicate discard-only TOML parse in `config/loader.rs`; added `file_utils_tests.rs`. Cut `options` & `db_fetch` by **2.4×–3.0×** (plus eliminates ~2,800+ `config.toml` reads in normal mode without `STAMP_ALBUMS_ROOT`) with exact `.stampalbum` parity! |
| **Step 1.3** — Deduplicate & short-circuit `.stampalbum` validation | Finding #5 | **DONE** | `9f6c88a2` *(+ `8e1e8975` UTF-8 fix)* | Short-circuited `inspect_album_format_status` when no legacy `.txt` sibling exists; moved cheap preconditions before validation in `active_converted_stampalbum_for_direct_render`; skipped pre-render status on direct render & post-render re-validation on the freshly rendered `.stampalbum` in both Compare & Bootstrap; switched header sniffers & `# NATIVE-TODO` scan to single-pass `BufReader`; fixed multi-byte UTF-8 slice boundary in `inspect_native_todo_markers` (`8e1e8975`, `345/345` passing). Eliminates **3 redundant full `.stampalbum` parse/layout passes** per click. |
| **Step 1.4** — Remove dead Bootstrap `.tmpimg` decode loop | Finding #6 | **DONE** | `de346a2f` | Removed the broken 1-line `normalize_album_images_for_pdf(&c.country)` call from `POST /api/generate-pdf-now` in `bootstrap.rs` (sole Rust caller; previously full-decoded every image in `Albums/<country>/images/` to RGBA8 and silently failed on unrecognized `.tmpimg` extension). Preserved `bootstrap.rs` and the public helper in `image_downloader.rs` cleanly. |
| **Step 1.5** — CoA `.png` cache fix & Flag double-decode | Finding #7 | **DONE** | `9c22888a` | Checked cached `{alpha}.png` alongside `{alpha}.svg` in `ensure_coat_of_arms_with_fetcher()` (zero live HTTPS calls on PNG cache hits); switched CoA & cached flag PNG validation to header-only `into_dimensions()`; skipped redundant copy/`fsync` when bytes already match; eliminated per-call `region_map` allocations; added mock-`Fetcher` unit test (`341/341` passing). `Real: Netherlands` `cover_globals` dropped `347 ms` → **`51 ms`** (`total = 442 ms`, **42.8× faster than baseline**). |
| **Step 1.6** — Placeholder TTF cache, decode-back removal & header dims | Findings #8, #9 | **DONE** | `933b4f24` | Cached `ab_glyph::FontArc` via `OnceLock` + path cache in `placeholder_image.rs`; removed discarded `load_config` & full PNG decode-back; switched `image_utils::get_image_dimensions()` to header-only `with_guessed_format().into_dimensions()` & cached embedded `B4-s.jpg` dims; guarded `emit_row_meta_diagnostics()` behind `show_stamps_per_row`; reused first-pass `estimate_real_dimensions()` in `series.rs`; added `image_utils_tests.rs` (`343/343` passing). `layout_emit` cut another **2.0×–3.2×** (overall **56.7×–93.9× faster than Phase 0** on Netherlands & Synthetic-600; Switzerland `page_gen` **110× faster**), with **EXACT** parity fingerprints! *(Full custom TrueType font import logged separately as `FS-09`.)* |
| **Phase 2** — Frontend Pre-Flight & Polling Hygiene | Finding #4, P-3 | **DONE** | `423c1a74` | Replaced full `load_stamps()` hydration in `colnect_pdf_options()` with a targeted 1–2 query SQL scan + lazy `ColnectOptionIndex` (`selection.rs`) preserving exact `stamps > colnect_stamps` precedence, SG variant matching, legacy no-reference fallback, and broken-schema error checks; added `dirty`/`ensureReady()`/`markDirty()` caching on `ReviewPdfFilters` so **Generate PDF Now** skips redundant `/api/review-pdf-options` round-trips when clean while invalidating on `/apply-matches` & `/delete-colnect-candidate`; added `inFlight` guard to `createRuntimeLogController`; paused health & runtime-log polling during in-flight PDF generation in both Compare and Bootstrap views (`344/344` Rust unit tests + `22/22` JS tests + Windows cross-check passing). `options` dropped from `94–108 ms` (`153–306 ms` baseline) to **`0 ms`** across all 3 albums (**>100× faster**). |
| **Phase 3** — SQLite Indexes & O(N²) Removal | Findings #2, #3, P-4 | **DONE** | `dd476667` | Added auto-migrated SQLite indexes `idx_stamps_series_year_sg` and `idx_stamps_year` (`init.rs`, `migrations/schema.rs`); guarded `enforce_runtime_schema_compatibility()` `uniq_key` backfill & `GROUP BY` duplicate scan with an O(log N) probe when `stamps_unique_uniq_key` exists; honored SQL year filtering (`operations.rs`, `stamp_album_db/queries.rs`); collapsed ~2,000+ per-stamp/per-series self-queries & unindexed `LIKE` scans into a bulk <=3-query `fetch_all_stamps_grouped_by_series()` + `ColnectLookupCache` (`stamp_loader.rs`); cached raw `db_catalog_code` so `resolve_heading_catalog_code()` executes 0 per-stamp SQL queries (`row_emit.rs`); removed unused duplicate `get_all_series()` call (`page_gen/mod.rs`); added `stamp_loader_tests.rs` (`347/347` lib + `4/4` db crate + Windows check passing). `db_fetch` dropped to **`4–9 ms`** (**11×–47× faster**), `Synthetic-600` **`282 ms`** (**133× vs baseline**), `Netherlands` **`255 ms`** (**74×**), `Switzerland` `page_gen` **`113 ms`** (**230×**), all with **EXACT** parity fingerprints! |
| **Phase 4** — Layout Memoization, Placeholder Reuse & Staging | Findings #8, #9, P-1 | **DONE** | `2e3ad7d7` *(+ `bf7da6a6` edge cases)* | Reused existing placeholder PNGs when header dimensions already match target px unless `placeholder_always_overwrite = true` (`placeholder_image.rs`, `tests/placeholder_image.rs`), plus embedded PNG `tEXt` label verification for punctuation-sanitized filenames & stale DB `images/no_image_*` detection (`bf7da6a6`); batched placeholder DB dimension updates into one SQLite `SAVEPOINT` transaction (`placeholders.rs`, `page_gen/mod.rs`); replaced O(R²) `partition_into_rows()` rescans with strict O(N) incremental `partition_into_rows_indexed()` pre-parsing `StampNativeStyle` once per stamp (`series.rs`); added `stamp_content_width_from_text()` / `stamp_content_height_from_text()` (`stamp_text.rs`) so each stamp builds `StampText` once and reuses it across partitioning, series height, header prep, page-break retries, and emission (`row_emit.rs`); streamlined `StampAlbumOnly` finalization via `center_pages_in_memory()` + `convert_txt_str_to_stampalbum()` (`postprocess.rs`, `convert.rs`, `page_gen/mod.rs`). `layout_emit` dropped another **2.1×–2.5×** to **`31–62 ms`** (**581×–601× vs Phase 0**); `Synthetic-600` **`179 ms`** (**210×**), `Netherlands` **`202 ms`** (**94×**), `Switzerland` `page_gen` **`63 ms`** (**412×**), all with **EXACT** parity fingerprints! |
| **Phase 5** — Native PDF Image Cache, Memory & Wrapping | Finding #10, P-5 | **DONE** | `b02d9b43` | Added occurrence-counted `PreparedImageCache` in `stamp_image.rs` wired into `write_imported_album_pdf()` (single-use stamp images bypass cache for zero extra RAM; repeated assets decode once and evict on final use); consumed `stamps.into_iter()` in `renderer::save_pdf()` to eliminate all `image.clone()` / heading / caption / label clones (~38 MB peak RAM saved on Switzerland); optimized `MeasuredText::wrapped_to_width()` (`text.rs`) from O(W²) `with_text()` re-encoding to O(W) incremental point-width measurement with normal-word fast path; added unit tests (`stamp_image_tests.rs`, `text_tests.rs`). Evaluated async worker offload (P-3): all 3 benchmark albums now complete in **0.16 s – 1.44 s** with polling cleanly paused, so no extra multi-connection worker complexity is needed. Full quality gate passed (`cargo test --all`: `349/349` lib + `4/4` db + all integration suites + `6/6` doctests + `22/22` JS + Windows check). |

### Measured Release Timings (`cargo test --release --test perf_generate_pdf_baseline`)

> All benchmarks run in `--release` mode against isolated temp copies (`STAMP_ALBUMS_ROOT=<tmp>`, read-only on reference albums). Parity fingerprints (`fp`) hash the normalized `.stampalbum` output (ignoring timestamp comments) so every optimization proves exact layout equivalence.

| Step | Benchmark | Stamps / Pages | `options` | `db_fetch` | `layout_emit` | `finalize` | `native_pdf` | **Total `gen+render`** | Parity `fp` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| **Phase 0 (Baseline)** `42fae547` | **Synthetic-600** | 540 / 91p | 160 ms | 190 ms | **37,266 ms** | 3 ms | 101 ms | **37,572 ms** | `0x765ec56e46fc24b3` |
| **Phase 0 (Baseline)** `42fae547` | **Real: Netherlands** | 408 / 71p | 153 ms | 180 ms | **18,614 ms** | 4 ms | 104 ms | **18,930 ms** *(22,401 ms w/o env override)* | `0xe023f4cd80bbadd9` |
| **Phase 0 (Baseline)** `42fae547` | **Real: Switzerland** | 618 / 134p | 306 ms | 352 ms | **25,559 ms** | 5 ms | 1,361 ms | **27,292 ms** | `0xdaccacfbfb241403` |
| **Step 1.1** `7f828bba` | **Synthetic-600** | 540 / 91p | 171 ms | 190 ms | **412 ms** *(90.5× faster)* | 3 ms | 101 ms | **719 ms** *(52.3× faster)* | `0x765ec56e46fc24b3` (EXACT) |
| **Step 1.1** `7f828bba` | **Real: Netherlands** | 408 / 71p | 227 ms | 171 ms | **207 ms** *(89.9× faster)* | 3 ms | 102 ms | **541 ms** *(35.0× faster)* | `0xe023f4cd80bbadd9` (EXACT) |
| **Step 1.1** `7f828bba` | **Real: Switzerland** | 618 / 134p | 255 ms | 305 ms | **316 ms** *(80.9× faster)* | 5 ms | 1,348 ms | **1,986 ms** *(13.7× faster)* | `0xdaccacfbfb241403` (EXACT) |
| **Step 1.2** `41ea98f5` | **Synthetic-600** | 540 / 91p | **112 ms** *(1.5× faster)* | **114 ms** *(1.7× faster)* | **371 ms** | 3 ms | 104 ms | **602 ms** *(62.4× vs baseline)* | `0x765ec56e46fc24b3` (EXACT) |
| **Step 1.2** `41ea98f5` | **Real: Netherlands** | 408 / 71p | **76 ms** *(3.0× faster)* | **72 ms** *(2.4× faster)* | **187 ms** | 3 ms | 102 ms | **722 ms** *(incl. 347 ms live CoA network spike — Step 1.5!)* | `0xe023f4cd80bbadd9` (EXACT) |
| **Step 1.2** `41ea98f5` | **Real: Switzerland** | 618 / 134p | **105 ms** *(2.4× faster)* | **122 ms** *(2.5× faster)* | **391 ms** | 5 ms | 1,382 ms | **1,913 ms** *(14.3× vs baseline)* | `0xdaccacfbfb241403` (EXACT) |
| **Step 1.5** `9c22888a` | **Real: Netherlands** | 408 / 71p | **91 ms** | **70 ms** | **200 ms** | 3 ms | 106 ms | **442 ms** *(42.8× vs baseline; `cover_globals` 347→51 ms)* | `0xc4cf8d8162528618` *(408 stamps, 71p, 3950 lines, 4416.9 KB exact; date rolled 12/18→12/19)* |
| **Step 1.6** `933b4f24` | **Synthetic-600** | 540 / 91p | **108 ms** | **109 ms** | **179 ms** *(208× vs baseline)* | 3 ms | 99 ms | **400 ms** *(93.9× vs baseline)* | `0x765ec56e46fc24b3` (EXACT) |
| **Step 1.6** `933b4f24` | **Real: Netherlands** | 408 / 71p | **94 ms** | **70 ms** | **95 ms** *(196× vs baseline)* | 3 ms | 107 ms | **334 ms** *(56.7× vs baseline)* | `0xe023f4cd80bbadd9` (EXACT) |
| **Step 1.6** `933b4f24` | **Real: Switzerland** | 618 / 134p | **104 ms** | **102 ms** | **121 ms** *(211× vs baseline)* | 7 ms | 1,482 ms | **1,726 ms** *(`page_gen` 236 ms = 110× vs baseline)* | `0xdaccacfbfb241403` (EXACT) |
| **Phase 2** `423c1a74` | **Synthetic-600** | 540 / 91p | **0 ms** *(>100× faster)* | **111 ms** | **185 ms** | 4 ms | 108 ms | **423 ms** *(88.8× vs baseline)* | `0x18ccfcf07bf3c893` *(91p, 540 stamps, 4606 lines, 1618.8 KB exact)* |
| **Phase 2** `423c1a74` | **Real: Netherlands** | 408 / 71p | **0 ms** *(>90× faster)* | **75 ms** | **99 ms** | 4 ms | 111 ms | **308 ms** *(61.5× vs baseline)* | `0x765fcae20e5a64f3` *(71p, 408 stamps, 3950 lines, 4416.9 KB exact)* |
| **Phase 2** `423c1a74` | **Real: Switzerland** | 618 / 134p | **0 ms** *(>100× faster)* | **97 ms** | **116 ms** | 6 ms | 1,430 ms | **1,664 ms** *(`page_gen` 226 ms = 115× vs baseline)* | `0x97648911b5b4d8a1` *(134p, 618 stamps, 6964 lines, 38167.1 KB exact)* |
| **Phase 3** `dd476667` | **Synthetic-600** | 540 / 91p | **0 ms** | **4 ms** *(47.5× vs baseline)* | **156 ms** | 3 ms | 106 ms | **282 ms** *(133.2× vs baseline)* | `0x18ccfcf07bf3c893` (EXACT) |
| **Phase 3** `dd476667` | **Real: Netherlands** | 408 / 71p | **0 ms** | **6 ms** *(30.0× vs baseline)* | **78 ms** | 3 ms | 105 ms | **255 ms** *(74.2× vs baseline)* | `0x765fcae20e5a64f3` (EXACT) |
| **Phase 3** `dd476667` | **Real: Switzerland** | 618 / 134p | **0 ms** | **9 ms** *(39.1× vs baseline)* | **94 ms** | 6 ms | 1,378 ms | **1,498 ms** *(`page_gen` 113 ms = 230× vs baseline)* | `0x97648911b5b4d8a1` (EXACT) |
| **Phase 4** `2e3ad7d7` | **Synthetic-600** | 540 / 91p | **0 ms** | **4 ms** | **62 ms** *(601× vs baseline)* | 3 ms | 97 ms | **179 ms** *(210× vs baseline)* | `0x18ccfcf07bf3c893` (EXACT) |
| **Phase 4** `2e3ad7d7` | **Real: Netherlands** | 408 / 71p | **0 ms** | **5 ms** | **31 ms** *(600× vs baseline)* | 3 ms | 105 ms | **202 ms** *(93.7× vs baseline)* | `0x765fcae20e5a64f3` (EXACT) |
| **Phase 4** `2e3ad7d7` | **Real: Switzerland** | 618 / 134p | **0 ms** | **8 ms** | **44 ms** *(581× vs baseline)* | 6 ms | 1,389 ms | **1,459 ms** *(`page_gen` 63 ms = 412× vs baseline)* | `0x97648911b5b4d8a1` (EXACT) |
| **Phase 5 (Final)** `b02d9b43` | **Synthetic-600** | 540 / 91p | **0 ms** | **4 ms** | **65 ms** | 3 ms | **103 ms** | **189 ms** *(199× vs baseline)* | `0x18ccfcf07bf3c893` (EXACT) |
| **Phase 5 (Final)** `b02d9b43` | **Real: Netherlands** | 408 / 71p | **0 ms** | **5 ms** | **32 ms** | 3 ms | **103 ms** | **161 ms** *(117.6× vs baseline; `page_gen` 51 ms)* | `0x765fcae20e5a64f3` (EXACT) |
| **Phase 5 (Final)** `b02d9b43` | **Real: Switzerland** | 618 / 134p | **0 ms** | **10 ms** | **43 ms** | 5 ms | **1,373 ms** *(-38 MB RAM)* | **1,443 ms** *(`page_gen` 63 ms = 412×; 18.9× total)* | `0x97648911b5b4d8a1` (EXACT) |

*Key Phase 0 observation:* Across all three albums, `layout_emit` accounts for **93.6%–99.2%** of total generation+render time (19×–369× slower than Native PDF rendering itself). Without `STAMP_ALBUMS_ROOT`, `Netherlands` + `Synthetic-600` also triggered **2,825 redundant `config.toml` disk reads/parses** (~3.5s extra on `Netherlands` alone).

