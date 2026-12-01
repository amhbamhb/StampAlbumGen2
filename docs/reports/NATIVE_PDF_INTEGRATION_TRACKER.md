# Native PDF Integration & Local Testing Tracker

**Branch:** `feature/native-pdf-integration` (local-only; do **not** push to GitHub until manual testing is approved)  
**Default Renderer:** `native_pdf` (`[runtime].pdf_renderer = "native_pdf"`, switchable to `"albumeasy"`)  
**Local Release Binary:** `target/release/stamp_album_gen2`  
**Started:** 2026-12-01

---

## How to Switch Renderers & Test Locally

1. **Default (`native_pdf`)** — In `config.toml` under `[runtime]`:
   ```toml
   [runtime]
   pdf_renderer = "native_pdf"
   ```
   No AlbumEasy executable is required. All enabled `[native_pdf.*]` settings in `config.toml` (or per-album `config.toml` overrides) are applied automatically.
2. **Switch back to AlbumEasy** — Change `[runtime].pdf_renderer`:
   ```toml
   [runtime]
   pdf_renderer = "albumeasy"
   albumeasy_cli_path = "/path/to/AlbumEasy"
   ```
   You can also edit `pdf_renderer` directly inside the Review UI **Edit Config** dialog; new PDF generations pick up the change immediately.
3. **Convert to `.stampalbum` (Review UI)** — When a country/theme album is open in Review UI, click **Convert to `.stampalbum`** beside **Generate PDF Now** / **Preview Last PDF**. This preserves the original `.txt` file, writes `<album>.stampalbum`, and reports any unsupported commands commented with `# NATIVE-TODO:`.

---

## Integration Checklist

| ID    | Category             | Item                                                                                                                                                                                                                                                                                           | Status | Notes                                                                                                                                                       |
| ----- | -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| NP-01 | Config               | Add `[runtime].pdf_renderer` (`"native_pdf"` \| `"albumeasy"`) defaulting to `"native_pdf"` in `config.rs`, `config_template.toml`, `config_full_example.toml`, and Review UI Config Editor                                                                                                    | Done   | Keeps `albumeasy_cli_path` intact for easy switching                                                                                                        |
| NP-02 | Backend Dispatch     | Dispatch PDF generation explicitly by `pdf_renderer` in `album_globals/mod.rs` and `external_album.rs` (no longer relying solely on empty `albumeasy_cli_path`)                                                                                                                                | Done   | Renders `.stampalbum` when using `native_pdf`                                                                                                               |
| NP-03 | Native Config Wiring | Wire all enabled `[native_pdf.*]` TOML settings (`border_colours`, `title`, `header`, `footer`, `footer_number`, `header_number`, `header_date`, `footer_date`, `crop_marks`, `decorative_border`, `rows`, `stamp_text`, `even_margins`) into `native_pdf::albumeasy::render_file_with_config` | Done   | "Big bang" wiring; supports global + per-album `config.toml` overrides                                                                                      |
| NP-04 | Command Gap          | Support `PAGE_TEXT_PARAGRAPH_START` / `PAGE_TEXT_PARAGRAPH_END` (Wikipedia pages) in `native_pdf::albumeasy`                                                                                                                                                                                   | Done   | Supports both generator & official AlbumEasy arg order, `LEFT`/`CENTRE`/`CENTER`/`RIGHT`/`JUSTIFIED`, wrapping, WinAnsi sanitization                        |
| NP-05 | Command Gap          | Support `STAMP_ADD` (text-only stamp boxes, e.g., US1847 path) in `native_pdf::albumeasy`                                                                                                                                                                                                      | Done   | Handles both standard AlbumEasy `STAMP_ADD` and legacy US1847 6-arg format + `STAMP_HEADING`                                                                |
| NP-06 | Command Gap          | Support `PAGE_RULE_H` (horizontal rules, e.g., commemorative generator) in `native_pdf::albumeasy`                                                                                                                                                                                             | Done   | Renders horizontal rule line at current `top` with thickness, padding, and vspace                                                                           |
| NP-07 | Command Gap          | Support `ROW_START_JS` (justified row spacing) in `native_pdf::albumeasy`                                                                                                                                                                                                                      | Done   | Completes all 3 `ROW_START_*` modes (`ES`, `FS`, `JS`)                                                                                                      |
| NP-08 | Review UI            | Enable PDF generation in Review UI without requiring `albumeasy_cli_path` when `pdf_renderer = "native_pdf"` (`compare.js`, `bootstrap.js`, `http_handlers.rs`, `review_ui.rs`, `external_album_api.rs`)                                                                                       | Done   | Close modal, Generate PDF button, skips AlbumEasy nag dialog after pull, External Album API                                                                 |
| NP-09 | Review UI            | Add **"Convert to `.stampalbum`"** button (Option A: visible when an album/country is open in Review UI) + backend endpoint `POST /convert-to-stampalbum`                                                                                                                                      | Done   | Preserves `.txt`, writes `.stampalbum`, reports converted/unsupported commands                                                                              |
| NP-10 | Verification         | Run `format-and-check.sh`, `cargo clippy --all-targets -- -D warnings`, unit & integration tests, and build local release binary (`cargo build --release`)                                                                                                                                     | Done   | 145/145 lib unit tests + all config/album/external + 35 native_pdf integration suites pass (2 pre-existing `main` color-format test mismatches noted below) |

---

## Known Edge Cases & Watch List (During Manual Testing)

| ID    | Area                | Description                                                                                                                                                                                                                                                                                                        | Status       | Resolution                                                     |
| ----- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------ | -------------------------------------------------------------- |
| WL-01 | `native_pdf` Layout | Long `PAGE_TEXT` / `PAGE_TEXT_CENTRE` / `PAGE_TEXT_RIGHT` lines exceeding content width currently hard-error instead of wrapping                                                                                                                                                                                   | Watching     | Evaluate wrapping vs error during manual test runs             |
| WL-02 | `native_pdf` Layout | Tight pages where `PAGE_VSPACE` or last row slightly exceeds `content_bounds.bottom` currently hard-error                                                                                                                                                                                                          | Watching     | Watch for real-world country albums hitting bottom overflow    |
| WL-03 | `native_pdf` Layout | Rows wider than `content_bounds` currently hard-error (`Imported AlbumEasy row exceeds the page width`)                                                                                                                                                                                                            | Watching     | Watch for wide stamps/miniature sheets                         |
| WL-04 | `native_pdf` Config | Overlapping header/footer/date/title elements when multiple `[native_pdf.*]` toggles are enabled simultaneously                                                                                                                                                                                                    | Watching     | Native overlap detector reports exact conflicting keys         |
| WL-05 | `native_pdf` Images | Missing or corrupt stamp/cover image paths referenced in `.txt`/`.stampalbum`                                                                                                                                                                                                                                      | Watching     | Verify error messages clearly identify missing image path      |
| WL-06 | Review UI           | Redesign of Review UI layout/UX                                                                                                                                                                                                                                                                                    | Deferred     | Explicitly deferred until native-pdf functionality is verified |
| WL-07 | Pre-existing Tests  | Two pre-existing tests on `main` (`native_pdf_explicit_settings::proof_options_are_validated_without_output_or_secret_echoes` for `#F80`, and `native_pdf_footer_import::native_footer_rejects_invalid_settings_duplicates_and_overflow` for 8-arg optional color) conflict with recent color-format PRs on `main` | Pre-existing | Untouched by this branch; fix separately if desired            |

---

## Manual Testing Issue Log (Add New Issues Here)

| Issue #      | Date | Country / Album | Renderer | Repro / Error Message | Status | Fix Commit / Notes |
| ------------ | ---- | --------------- | -------- | --------------------- | ------ | ------------------ |
| _(none yet)_ | —    | —               | —        | —                     | —      | —                  |
